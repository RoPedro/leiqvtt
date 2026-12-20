//! Upload and background import of compendium ZIPs (docs/TODO.md §1, "Import pipeline").
//!
//! Uploads arrive in chunks and are written to `<data dir>/uploads/<id>.zip`. Their
//! progress lives in memory: after a restart, partial uploads are deleted and the client
//! starts over. One import runs at a time; its ZIP is deleted when it ends.

use std::collections::{HashMap, VecDeque};
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use leiqvtt_compendium::fivetools;
use leiqvtt_protocol::{ErrorBody, ImportJob, ImportState, UploadStatus};
use sqlx::SqlitePool;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

use super::files::{ZipFiles, ZipOpenError};
use super::store::{self, StoreProgress};

/// Largest file that can be uploaded. The whole 5etools data folder zips to ~27 MB.
pub const MAX_UPLOAD_BYTES: u64 = 1024 * 1024 * 1024;
/// Largest chunk accepted in one request.
pub const CHUNK_SIZE_MAX: u64 = 8 * 1024 * 1024;
/// Unfinished uploads kept at once (each reserves disk space).
const MAX_PENDING_UPLOADS: usize = 4;
/// Finished jobs remembered for status queries.
const KEEP_FINISHED_JOBS: usize = 20;

/// Why an upload or import request was refused. Each maps to a stable API error code.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("no such upload")]
    UploadNotFound,
    #[error("no such import")]
    JobNotFound,
    #[error("the file name must end in .zip")]
    NotZipName,
    #[error("the file is larger than {MAX_UPLOAD_BYTES} bytes")]
    UploadTooLarge,
    #[error("too many unfinished uploads")]
    TooManyUploads,
    #[error("a chunk may be at most {CHUNK_SIZE_MAX} bytes")]
    ChunkTooLarge,
    #[error("the chunk goes past the end of the file")]
    ChunkPastEnd,
    #[error("expected offset {expected}")]
    OffsetMismatch { expected: u64 },
    #[error("the upload is not complete")]
    Incomplete,
    #[error("another import is running")]
    Busy,
    #[error("not a valid ZIP: {0}")]
    InvalidZip(String),
    #[error("no 5etools data folder in the ZIP")]
    NotFiveTools,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl ImportError {
    /// Stable code for the API (part of the protocol contract).
    pub fn code(&self) -> &'static str {
        match self {
            ImportError::UploadNotFound => "upload_not_found",
            ImportError::JobNotFound => "import_not_found",
            ImportError::NotZipName => "invalid_file_name",
            ImportError::UploadTooLarge => "upload_too_large",
            ImportError::TooManyUploads => "too_many_uploads",
            ImportError::ChunkTooLarge => "chunk_too_large",
            ImportError::ChunkPastEnd => "chunk_past_end",
            ImportError::OffsetMismatch { .. } => "upload_offset_mismatch",
            ImportError::Incomplete => "upload_incomplete",
            ImportError::Busy => "import_in_progress",
            ImportError::InvalidZip(_) => "invalid_zip",
            ImportError::NotFiveTools => "not_5etools",
            ImportError::Io(_) => "internal",
        }
    }
}

#[derive(Debug)]
struct Upload {
    id: String,
    file_name: String,
    size: u64,
    received: u64,
    path: PathBuf,
}

impl Upload {
    fn status(&self) -> UploadStatus {
        UploadStatus {
            upload_id: self.id.clone(),
            file_name: self.file_name.clone(),
            size_bytes: self.size,
            received_bytes: self.received,
            chunk_size_max: CHUNK_SIZE_MAX,
        }
    }
}

#[derive(Default)]
struct Jobs {
    by_id: HashMap<String, ImportJob>,
    finished: VecDeque<String>,
    running: Option<String>,
}

/// Shared upload and import state (one per server).
pub struct Imports {
    dir: PathBuf,
    uploads: Mutex<HashMap<String, Arc<tokio::sync::Mutex<Upload>>>>,
    jobs: Arc<Mutex<Jobs>>,
}

/// A poisoned lock only means another request panicked; the data is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Imports {
    /// Uses `<data_dir>/uploads`, deleting leftovers from before a restart.
    pub fn new(data_dir: &Path) -> std::io::Result<Self> {
        let dir = data_dir.join("uploads");
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            uploads: Mutex::default(),
            jobs: Arc::default(),
        })
    }

    fn upload(&self, id: &str) -> Result<Arc<tokio::sync::Mutex<Upload>>, ImportError> {
        lock(&self.uploads)
            .get(id)
            .cloned()
            .ok_or(ImportError::UploadNotFound)
    }

    pub fn create_upload(&self, file_name: &str, size: u64) -> Result<UploadStatus, ImportError> {
        let file_name = file_name.trim();
        if !file_name.to_lowercase().ends_with(".zip") {
            return Err(ImportError::NotZipName);
        }
        if size == 0 || size > MAX_UPLOAD_BYTES {
            return Err(ImportError::UploadTooLarge);
        }
        let mut uploads = lock(&self.uploads);
        if uploads.len() >= MAX_PENDING_UPLOADS {
            return Err(ImportError::TooManyUploads);
        }
        let id = uuid::Uuid::now_v7().to_string();
        let upload = Upload {
            path: self.dir.join(format!("{id}.zip")),
            id: id.clone(),
            file_name: file_name.to_owned(),
            size,
            received: 0,
        };
        let status = upload.status();
        uploads.insert(id, Arc::new(tokio::sync::Mutex::new(upload)));
        Ok(status)
    }

    pub async fn upload_status(&self, id: &str) -> Result<UploadStatus, ImportError> {
        Ok(self.upload(id)?.lock().await.status())
    }

    /// Writes one chunk at `offset`, which must be where the previous chunk ended.
    pub async fn write_chunk(
        &self,
        id: &str,
        offset: u64,
        bytes: &[u8],
    ) -> Result<UploadStatus, ImportError> {
        let upload = self.upload(id)?;
        let mut upload = upload.lock().await;
        if offset != upload.received {
            return Err(ImportError::OffsetMismatch {
                expected: upload.received,
            });
        }
        let len = bytes.len() as u64;
        if len > CHUNK_SIZE_MAX {
            return Err(ImportError::ChunkTooLarge);
        }
        if offset + len > upload.size {
            return Err(ImportError::ChunkPastEnd);
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&upload.path)
            .await?;
        // Drop anything a failed earlier write left past `received`, then append.
        file.set_len(offset).await?;
        file.seek(SeekFrom::Start(offset)).await?;
        file.write_all(bytes).await?;
        file.flush().await?;
        upload.received += len;
        Ok(upload.status())
    }

    pub async fn cancel_upload(&self, id: &str) -> Result<(), ImportError> {
        let upload = lock(&self.uploads)
            .remove(id)
            .ok_or(ImportError::UploadNotFound)?;
        let path = upload.lock().await.path.clone();
        remove_file(&path).await;
        Ok(())
    }

    pub fn job(&self, id: &str) -> Result<ImportJob, ImportError> {
        lock(&self.jobs)
            .by_id
            .get(id)
            .cloned()
            .ok_or(ImportError::JobNotFound)
    }

    /// Checks the upload is a complete 5etools ZIP, then imports it in the background.
    pub async fn start_import(
        &self,
        id: &str,
        sources: Vec<String>,
        db: SqlitePool,
    ) -> Result<ImportJob, ImportError> {
        let upload = self.upload(id)?;
        let upload = upload.lock().await;
        if upload.received != upload.size {
            return Err(ImportError::Incomplete);
        }
        if lock(&self.jobs).running.is_some() {
            return Err(ImportError::Busy);
        }
        // Opening reads only the ZIP's directory: quick, and bad files fail right away.
        let path = upload.path.clone();
        let files = tokio::task::spawn_blocking(move || ZipFiles::open(&path))
            .await
            .map_err(|e| ImportError::Io(std::io::Error::other(e)))?
            .map_err(|e| match e {
                ZipOpenError::Io(e) => ImportError::Io(e),
                ZipOpenError::InvalidZip(e) => ImportError::InvalidZip(e.to_string()),
                ZipOpenError::NotFiveTools => ImportError::NotFiveTools,
            })?;

        let job = ImportJob {
            job_id: uuid::Uuid::now_v7().to_string(),
            state: ImportState::Reading,
            sources_total: 0,
            sources_done: 0,
            current_source: None,
            entries_stored: 0,
            warnings: 0,
            skipped_files: 0,
            unrecognized_files: 0,
            sources_unchanged: 0,
            error: None,
        };
        {
            let mut jobs = lock(&self.jobs);
            if jobs.running.is_some() {
                return Err(ImportError::Busy);
            }
            jobs.running = Some(job.job_id.clone());
            jobs.by_id.insert(job.job_id.clone(), job.clone());
        }
        // From here on the upload belongs to the job: no more chunks, no cancel.
        lock(&self.uploads).remove(id);
        let path = upload.path.clone();
        drop(upload);

        let jobs = Arc::clone(&self.jobs);
        let job_id = job.job_id.clone();
        tokio::spawn(async move {
            let result = run_import(files, &sources, &db, &jobs, &job_id).await;
            remove_file(&path).await;
            let mut all = lock(&jobs);
            if let Some(job) = all.by_id.get_mut(&job_id) {
                job.current_source = None;
                match result {
                    Ok(()) => job.state = ImportState::Done,
                    Err(error) => {
                        tracing::error!("compendium import {job_id} failed: {error}");
                        job.state = ImportState::Failed;
                        job.error = Some(ErrorBody {
                            code: error.code().to_owned(),
                            message: error.to_string(),
                        });
                    }
                }
            }
            all.running = None;
            all.finished.push_back(job_id);
            while all.finished.len() > KEEP_FINISHED_JOBS {
                if let Some(old) = all.finished.pop_front() {
                    all.by_id.remove(&old);
                }
            }
        });
        Ok(job)
    }
}

async fn remove_file(path: &Path) {
    if let Err(e) = tokio::fs::remove_file(path).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("could not delete {}: {e}", path.display());
    }
}

fn update(jobs: &Mutex<Jobs>, job_id: &str, f: impl FnOnce(&mut ImportJob)) {
    if let Some(job) = lock(jobs).by_id.get_mut(job_id) {
        f(job);
    }
}

async fn run_import(
    files: ZipFiles,
    sources: &[String],
    db: &SqlitePool,
    jobs: &Mutex<Jobs>,
    job_id: &str,
) -> Result<(), ImportError> {
    let catalog = tokio::task::spawn_blocking(move || fivetools::load(&files))
        .await
        .map_err(|e| ImportError::Io(std::io::Error::other(e)))?
        .map_err(|e| match e {
            fivetools::LoadError::NotFiveTools(_) => ImportError::NotFiveTools,
            fivetools::LoadError::Files(e) => ImportError::InvalidZip(e.to_string()),
        })?;
    for warning in &catalog.warnings {
        let entry = warning.entry.as_deref().unwrap_or("-");
        tracing::warn!(
            "compendium import {job_id}: {} [{entry}]: {}",
            warning.file,
            warning.message
        );
    }
    tracing::info!(
        "compendium import {job_id}: read {}",
        catalog.kind_summary()
    );
    tracing::info!(
        "compendium import {job_id}: files not imported: {}",
        catalog.skipped_summary()
    );
    let unrecognized = catalog
        .skipped
        .iter()
        .filter(|s| s.reason == leiqvtt_compendium::SkipReason::Unknown)
        .count();
    let total = store::selected_sources(&catalog, sources).len();
    update(jobs, job_id, |job| {
        job.state = ImportState::Storing;
        job.sources_total = u32::try_from(total).unwrap_or(u32::MAX);
        job.warnings = u32::try_from(catalog.warnings.len()).unwrap_or(u32::MAX);
        job.skipped_files = u32::try_from(catalog.skipped.len()).unwrap_or(u32::MAX);
        job.unrecognized_files = u32::try_from(unrecognized).unwrap_or(u32::MAX);
    });
    let summary = store::store(db, &catalog, sources, |progress| {
        update(jobs, job_id, |job| match progress {
            StoreProgress::Started { source } => job.current_source = Some(source.to_owned()),
            StoreProgress::Unchanged { .. } => {
                job.sources_done += 1;
                job.sources_unchanged += 1;
            }
            StoreProgress::Finished { entries, .. } => {
                job.sources_done += 1;
                job.entries_stored += entries as u64;
            }
        });
    })
    .await
    .map_err(|e| ImportError::Io(std::io::Error::other(e)))?;
    tracing::info!(
        "compendium import {job_id}: stored {} sources ({} entries), {} unchanged",
        summary.sources.len(),
        summary.entries(),
        summary.unchanged.len()
    );
    Ok(())
}
