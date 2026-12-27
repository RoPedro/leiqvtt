//! Uploaded images (docs/TODO.md §9 and §8): bytes in `<data_dir>/assets/<id>`, library
//! thumbnails in `<id>.thumb` next to them, metadata in the `assets` table.
//!
//! The type is detected from the bytes (PNG, JPEG, WebP), never from what the client
//! says. A player may read an asset they uploaded, or one used by a document they may
//! see or a scene they may open, or one shown to them by a temporary reveal while it is open ([`Grants`]).

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use leiqvtt_protocol::{
    ASSET_NAME_MAX, ASSET_SIDE_MAX, Asset, PLAYER_ASSET_SIDE_MAX, User, UserRole,
};
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::documents::VISIBLE_TO_PLAYER;
use crate::scenes;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("no such image")]
    NotFound,
    #[error("the image is used by a document or a scene")]
    InUse,
    #[error("the image is larger than {0} bytes")]
    TooLarge(usize),
    #[error("each side of the image is at most {0} pixels")]
    DimensionsTooLarge(u32),
    #[error("only PNG, JPEG and WebP images are accepted")]
    UnsupportedType,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl AssetError {
    pub fn code(&self) -> &'static str {
        match self {
            AssetError::NotFound => "asset_not_found",
            AssetError::InUse => "asset_in_use",
            AssetError::TooLarge(_) => "asset_too_large",
            AssetError::DimensionsTooLarge(_) => "asset_dimensions_too_large",
            AssetError::UnsupportedType => "asset_type_unsupported",
            AssetError::Io(_) | AssetError::Database(_) => "internal",
        }
    }
}

/// The image type, from its first bytes.
pub fn detect(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Where asset files live.
pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("assets")
}

fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join(id)
}

/// Longest side of a thumbnail, in pixels.
const THUMBNAIL_SIDE: u32 = 256;

/// One image is decoded at a time: a large one takes hundreds of MB while it is open.
static DECODING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

fn thumbnail_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}{THUMBNAIL_SUFFIX}"))
}

const THUMBNAIL_SUFFIX: &str = ".thumb";

/// Writes under a temporary name, then renames: a crash never leaves a half file under a
/// real name.
async fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let partial = path.with_extension("part");
    tokio::fs::write(&partial, bytes).await?;
    tokio::fs::rename(&partial, path).await
}

fn reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, AssetError> {
    let format = detect(bytes)
        .and_then(ImageFormat::from_mime_type)
        .ok_or(AssetError::UnsupportedType)?;
    Ok(ImageReader::with_format(Cursor::new(bytes), format))
}

/// Width and height as displayed, from the header alone: nothing is decoded. Cameras store
/// photos sideways with a note on how to turn them.
fn dimensions(bytes: &[u8]) -> Result<(u32, u32), AssetError> {
    let mut decoder = reader(bytes)?
        .into_decoder()
        .map_err(|_| AssetError::UnsupportedType)?;
    let (width, height) = decoder.dimensions();
    Ok(match decoder.orientation() {
        Ok(
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH,
        ) => (height, width),
        _ => (width, height),
    })
}

/// A small WebP of the image. Decodes all of it, so it also proves the image is whole.
fn thumbnail(bytes: &[u8]) -> Result<Vec<u8>, AssetError> {
    let unsupported = |_| AssetError::UnsupportedType;
    let mut decoder = reader(bytes)?.into_decoder().map_err(unsupported)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(unsupported)?;
    if image.width().max(image.height()) > THUMBNAIL_SIDE {
        image = image.thumbnail(THUMBNAIL_SIDE, THUMBNAIL_SIDE);
    }
    image.apply_orientation(orientation);
    let mut webp = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.into_rgba8())
        .write_to(&mut webp, ImageFormat::WebP)
        .map_err(unsupported)?;
    Ok(webp.into_inner())
}

/// The file's name without control characters, cut to the limit.
fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(ASSET_NAME_MAX)
        .collect();
    name.trim().to_owned()
}

/// An image to store. The caller checked who may upload it, and its size in bytes.
pub struct Upload<'a> {
    pub campaign_id: &'a str,
    pub owner: &'a User,
    pub name: &'a str,
    pub in_library: bool,
    pub bytes: Bytes,
}

/// Checks and stores an upload.
pub async fn store(pool: &SqlitePool, dir: &Path, upload: Upload<'_>) -> Result<Asset, AssetError> {
    let bytes = upload.bytes;
    let content_type = detect(&bytes).ok_or(AssetError::UnsupportedType)?;
    let (width, height) = dimensions(&bytes)?;
    let side_max = if upload.owner.role == UserRole::Admin {
        ASSET_SIDE_MAX
    } else {
        PLAYER_ASSET_SIDE_MAX
    };
    if width.max(height) > side_max {
        return Err(AssetError::DimensionsTooLarge(side_max));
    }
    let id = uuid::Uuid::now_v7().to_string();
    let sha256 = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();

    tokio::fs::create_dir_all(dir).await?;
    if upload.in_library {
        let _one = DECODING.acquire().await.map_err(std::io::Error::other)?;
        let bytes = bytes.clone(); // shares the same memory
        let small = tokio::task::spawn_blocking(move || thumbnail(&bytes))
            .await
            .map_err(std::io::Error::other)??;
        write(&thumbnail_file(dir, &id), &small).await?;
    }
    write(&file(dir, &id), &bytes).await?;

    let name = clean_name(upload.name);
    let created_at: String = sqlx::query_scalar(
        "INSERT INTO assets (id, campaign_id, owner_id, name, content_type, size_bytes, width,
                             height, in_library, sha256, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         RETURNING created_at",
    )
    .bind(&id)
    .bind(upload.campaign_id)
    .bind(&upload.owner.id)
    .bind(&name)
    .bind(content_type)
    .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
    .bind(width)
    .bind(height)
    .bind(upload.in_library)
    .bind(sha256)
    .fetch_one(pool)
    .await?;
    Ok(Asset {
        id,
        campaign_id: upload.campaign_id.to_owned(),
        name,
        content_type: content_type.to_owned(),
        size_bytes: bytes.len() as u64,
        width: Some(width),
        height: Some(height),
        created_at,
    })
}

const COLUMNS: &str =
    "id, campaign_id, owner_id, name, content_type, size_bytes, width, height, created_at";

fn from_row(row: &SqliteRow) -> Result<Asset, sqlx::Error> {
    Ok(Asset {
        id: row.try_get("id")?,
        campaign_id: row.try_get("campaign_id")?,
        name: row.try_get("name")?,
        content_type: row.try_get("content_type")?,
        size_bytes: u64::try_from(row.try_get::<i64, _>("size_bytes")?).unwrap_or(0),
        width: row.try_get("width")?,
        height: row.try_get("height")?,
        created_at: row.try_get("created_at")?,
    })
}

/// The library as `viewer` may see it, newest first: all of it for the GM, their own
/// uploads for a player.
pub async fn library(
    pool: &SqlitePool,
    campaign_id: &str,
    viewer: &User,
) -> Result<Vec<Asset>, AssetError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM assets
         WHERE campaign_id = ? AND in_library = 1 AND (? OR owner_id = ?)
         ORDER BY id DESC"
    )))
    .bind(campaign_id)
    .bind(viewer.role == UserRole::Admin)
    .bind(&viewer.id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(from_row).collect::<Result<_, _>>()?)
}

/// Deletes a library image and its files, unless a document or a scene uses it.
pub async fn delete(
    pool: &SqlitePool,
    dir: &Path,
    campaign_id: &str,
    id: &str,
) -> Result<(), AssetError> {
    let deleted = sqlx::query(
        "DELETE FROM assets
         WHERE id = ? AND campaign_id = ? AND in_library = 1
           AND NOT EXISTS (SELECT 1 FROM documents WHERE image_asset_id = assets.id)
           AND NOT EXISTS (SELECT 1 FROM scene_images i JOIN scenes s ON s.id = i.scene_id
                           WHERE i.asset_id = assets.id AND s.deleted_at IS NULL)",
    )
    .bind(id)
    .bind(campaign_id)
    .execute(pool)
    .await?
    .rows_affected();
    if deleted == 0 {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM assets
                            WHERE id = ? AND campaign_id = ? AND in_library = 1)",
        )
        .bind(id)
        .bind(campaign_id)
        .fetch_one(pool)
        .await?;
        return Err(if exists {
            AssetError::InUse
        } else {
            AssetError::NotFound
        });
    }
    // The row is gone: a file that can't be removed now is swept at the next start.
    for path in [file(dir, id), thumbnail_file(dir, id)] {
        if let Err(e) = tokio::fs::remove_file(&path).await {
            tracing::warn!("couldn't remove {}: {e}", path.display());
        }
    }
    Ok(())
}

/// An asset's metadata plus who uploaded it.
pub struct StoredAsset {
    pub asset: Asset,
    pub owner_id: Option<String>,
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<StoredAsset, AssetError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM assets WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AssetError::NotFound)?;
    Ok(StoredAsset {
        asset: from_row(&row)?,
        owner_id: row.try_get("owner_id")?,
    })
}

/// Whether `viewer` (a member of the asset's game) may read it.
pub async fn may_read(
    pool: &SqlitePool,
    grants: &Grants,
    stored: &StoredAsset,
    viewer: &User,
) -> Result<bool, AssetError> {
    if viewer.role == UserRole::Admin
        || stored.owner_id.as_deref() == Some(viewer.id.as_str())
        || grants.allows(&stored.asset.id, &viewer.id)
    {
        return Ok(true);
    }
    let query = format!(
        "SELECT EXISTS (SELECT 1 FROM documents d
                        WHERE d.image_asset_id = ? AND d.campaign_id = ? AND {VISIBLE_TO_PLAYER})"
    );
    let visible: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(&stored.asset.id)
        .bind(&stored.asset.campaign_id)
        .bind(&viewer.id)
        .bind(&viewer.id)
        .fetch_one(pool)
        .await?;
    Ok(visible
        || scenes::show_asset(pool, &stored.asset.campaign_id, &stored.asset.id, viewer).await?)
}

/// Width and height in pixels. Images from before the library have none noted down: they are
/// read from the file, once.
pub async fn pixels(
    pool: &SqlitePool,
    dir: &Path,
    asset: &Asset,
) -> Result<(u32, u32), AssetError> {
    if let (Some(width), Some(height)) = (asset.width, asset.height) {
        return Ok((width, height));
    }
    let (width, height) = dimensions(&read(dir, &asset.id).await?)?;
    sqlx::query("UPDATE assets SET width = ?, height = ? WHERE id = ?")
        .bind(width)
        .bind(height)
        .bind(&asset.id)
        .execute(pool)
        .await?;
    Ok((width, height))
}

pub async fn read(dir: &Path, id: &str) -> Result<Vec<u8>, AssetError> {
    read_file(&file(dir, id)).await
}

/// Not found for images outside the library: they have no thumbnail.
pub async fn read_thumbnail(dir: &Path, id: &str) -> Result<Vec<u8>, AssetError> {
    read_file(&thumbnail_file(dir, id)).await
}

async fn read_file(path: &Path) -> Result<Vec<u8>, AssetError> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(AssetError::NotFound),
        Err(e) => Err(e.into()),
    }
}

/// Deletes files without a row (their game was deleted, or a write was interrupted).
/// Run at startup.
pub async fn sweep_orphans(pool: &SqlitePool, dir: &Path) -> Result<usize, AssetError> {
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.into()),
    };
    let known: std::collections::HashSet<String> =
        sqlx::query_scalar::<_, String>("SELECT id FROM assets")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
    let mut removed = 0;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let id = name.strip_suffix(THUMBNAIL_SUFFIX).unwrap_or(&name);
        if !known.contains(id) {
            tokio::fs::remove_file(entry.path()).await?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Short-lived read access for temporary reveals: the popup's image must load for the
/// players it was shown to, but not after it closed.
#[derive(Default)]
pub struct Grants {
    // (asset id, user id or None for every player of the asset's game) → until
    entries: Mutex<HashMap<(String, Option<String>), Instant>>,
}

impl Grants {
    pub fn grant(&self, asset_id: &str, user_ids: Option<&[String]>, for_how_long: Duration) {
        let until = Instant::now() + for_how_long;
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.retain(|_, until| *until > Instant::now());
        match user_ids {
            None => {
                entries.insert((asset_id.to_owned(), None), until);
            }
            Some(ids) => {
                for id in ids {
                    entries.insert((asset_id.to_owned(), Some(id.clone())), until);
                }
            }
        }
    }

    /// Callers have already checked that the user belongs to the asset's game.
    pub fn allows(&self, asset_id: &str, user_id: &str) -> bool {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        [None, Some(user_id.to_owned())].into_iter().any(|user| {
            entries
                .get(&(asset_id.to_owned(), user))
                .is_some_and(|until| *until > now)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_types_from_bytes() {
        assert_eq!(detect(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(detect(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(detect(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(detect(b"<svg xmlns=..."), None);
        assert_eq!(detect(b"GIF89a"), None);
    }

    #[test]
    fn grants_expire_and_target_users() {
        let grants = Grants::default();
        grants.grant("a", Some(&["ana".to_owned()]), Duration::from_secs(60));
        assert!(grants.allows("a", "ana"));
        assert!(!grants.allows("a", "bia"));
        grants.grant("b", None, Duration::ZERO);
        assert!(!grants.allows("b", "ana"));
    }
}
