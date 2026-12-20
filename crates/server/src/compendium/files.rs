//! Where import files come from: a folder on disk or a ZIP archive. Both find the 5etools
//! `data/` folder inside whatever the user pointed at, and refuse paths that escape it.

use std::cell::RefCell;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Component, Path, PathBuf};

use leiqvtt_compendium::{DataFiles, FilesError};
use zip::ZipArchive;

/// Largest single file read from an import (the biggest 5etools file is a few MB).
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Total bytes read from one ZIP, against archives that unpack to far more than they claim.
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// The file the data root is recognized by.
const MARKER: &str = "books.json";

fn check_relative(path: &str) -> Result<(), FilesError> {
    let ok = !path.is_empty()
        && !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(FilesError(format!("refused path \"{path}\"")))
    }
}

/// A 5etools folder on disk: the folder itself, its `data/` subfolder, or a data folder.
#[derive(Debug)]
pub struct DirFiles {
    root: PathBuf,
}

impl DirFiles {
    pub fn open(path: &Path) -> Result<Self, FilesError> {
        for root in [path.join("data"), path.to_path_buf()] {
            if root.join(MARKER).is_file() {
                return Ok(Self { root });
            }
        }
        Err(FilesError(format!(
            "no 5etools data folder ({MARKER}) in {}",
            path.display()
        )))
    }
}

impl DataFiles for DirFiles {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        check_relative(path)?;
        let full = self.root.join(path);
        match std::fs::metadata(&full) {
            Ok(meta) if meta.len() > MAX_FILE_BYTES => {
                Err(FilesError(format!("{path} is too large")))
            }
            Ok(_) => std::fs::read(&full)
                .map(Some)
                .map_err(|e| FilesError(format!("{path}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(FilesError(format!("{path}: {e}"))),
        }
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        let mut out = Vec::new();
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            let read = std::fs::read_dir(&folder)
                .map_err(|e| FilesError(format!("{}: {e}", folder.display())))?;
            for item in read {
                let item = item.map_err(|e| FilesError(e.to_string()))?;
                let path = item.path();
                // Symlinks are neither followed nor listed, like `read` never escapes the root.
                let kind = item.file_type().map_err(|e| FilesError(e.to_string()))?;
                if kind.is_dir() {
                    folders.push(path);
                } else if kind.is_file()
                    && let Ok(relative) = path.strip_prefix(&self.root)
                {
                    let parts: Vec<String> = relative
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    out.push(parts.join("/"));
                }
            }
        }
        Ok(out)
    }
}

/// A ZIP of the 5etools folder (or of just `data/`), read without unpacking it to disk.
pub struct ZipFiles {
    archive: RefCell<ZipArchive<BufReader<File>>>,
    /// Path inside the archive that holds `books.json`, for example `5etools/data/`.
    prefix: String,
    read_total: RefCell<u64>,
}

/// Why a ZIP can't be used.
#[derive(Debug, thiserror::Error)]
pub enum ZipOpenError {
    #[error("{0}")]
    Io(std::io::Error),
    #[error("not a valid ZIP: {0}")]
    InvalidZip(zip::result::ZipError),
    #[error("no 5etools data folder ({MARKER}) in the ZIP")]
    NotFiveTools,
}

impl From<ZipOpenError> for FilesError {
    fn from(error: ZipOpenError) -> Self {
        FilesError(error.to_string())
    }
}

impl ZipFiles {
    pub fn open(path: &Path) -> Result<Self, ZipOpenError> {
        let file = File::open(path).map_err(ZipOpenError::Io)?;
        let archive = ZipArchive::new(BufReader::new(file)).map_err(ZipOpenError::InvalidZip)?;
        // The shallowest books.json wins (adventure folders don't have one, but be safe).
        let prefix = archive
            .file_names()
            .filter_map(Result::ok)
            .filter(|name| name == MARKER || name.ends_with(&format!("/{MARKER}")))
            .min_by_key(|name| name.matches('/').count())
            .map(|name| name[..name.len() - MARKER.len()].to_owned())
            .ok_or(ZipOpenError::NotFiveTools)?;
        Ok(Self {
            archive: RefCell::new(archive),
            prefix,
            read_total: RefCell::new(0),
        })
    }
}

impl DataFiles for ZipFiles {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        check_relative(path)?;
        let mut archive = self.archive.borrow_mut();
        let mut file = match archive.by_name(&format!("{}{path}", self.prefix)) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(FilesError(format!("{path}: {e}"))),
        };
        if file.size() > MAX_FILE_BYTES {
            return Err(FilesError(format!("{path} is too large")));
        }
        // Don't trust the declared size: read at most one byte more than the limit.
        let mut bytes = Vec::with_capacity(file.size() as usize);
        (&mut file)
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| FilesError(format!("{path}: {e}")))?;
        let mut total = self.read_total.borrow_mut();
        *total += bytes.len() as u64;
        if bytes.len() as u64 > MAX_FILE_BYTES || *total > MAX_TOTAL_BYTES {
            return Err(FilesError(
                "the ZIP unpacks to more data than allowed".to_owned(),
            ));
        }
        Ok(Some(bytes))
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        let archive = self.archive.borrow();
        Ok(archive
            .file_names()
            .filter_map(Result::ok)
            .filter_map(|name| name.strip_prefix(self.prefix.as_str()).map(str::to_owned))
            .filter(|name| !name.is_empty() && !name.ends_with('/'))
            .collect())
    }
}

/// Opens a folder or a `.zip` file.
pub fn open(path: &Path) -> Result<Box<dyn DataFiles + Send>, FilesError> {
    if path.is_dir() {
        Ok(Box::new(DirFiles::open(path)?))
    } else {
        Ok(Box::new(ZipFiles::open(path)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_escaping_paths() {
        for bad in ["../secret", "/etc/passwd", "a/../../b", "a\\b", ""] {
            assert!(check_relative(bad).is_err(), "{bad}");
        }
        assert!(check_relative("bestiary/bestiary-mm.json").is_ok());
    }
}
