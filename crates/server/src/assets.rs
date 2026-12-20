//! Uploaded images (docs/TODO.md §8): bytes in `<data_dir>/assets/<id>`, metadata in the
//! `assets` table.
//!
//! The type is detected from the bytes (PNG, JPEG, WebP), never from what the client
//! says. A player may read an asset they uploaded, or one used by a document they may
//! see, or one shown to them by a temporary reveal while it is open ([`Grants`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use leiqvtt_protocol::{ASSET_SIZE_MAX, Asset, User, UserRole};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};

use crate::documents::VISIBLE_TO_PLAYER;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("no such image")]
    NotFound,
    #[error("images are at most {ASSET_SIZE_MAX} bytes")]
    TooLarge,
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
            AssetError::TooLarge => "asset_too_large",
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

/// Checks and stores an upload.
pub async fn store(
    pool: &SqlitePool,
    dir: &Path,
    campaign_id: &str,
    owner: &User,
    bytes: &[u8],
) -> Result<Asset, AssetError> {
    if bytes.len() > ASSET_SIZE_MAX {
        return Err(AssetError::TooLarge);
    }
    let content_type = detect(bytes).ok_or(AssetError::UnsupportedType)?;
    let id = uuid::Uuid::now_v7().to_string();
    let sha256 = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();

    // Write under a temporary name, then rename: a crash never leaves a half file under
    // a real id.
    tokio::fs::create_dir_all(dir).await?;
    let partial = dir.join(format!("{id}.part"));
    tokio::fs::write(&partial, bytes).await?;
    tokio::fs::rename(&partial, file(dir, &id)).await?;

    let created_at: String = sqlx::query_scalar(
        "INSERT INTO assets (id, campaign_id, owner_id, content_type, size_bytes, sha256,
                             created_at)
         VALUES (?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         RETURNING created_at",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(&owner.id)
    .bind(content_type)
    .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
    .bind(sha256)
    .fetch_one(pool)
    .await?;
    Ok(Asset {
        id,
        campaign_id: campaign_id.to_owned(),
        content_type: content_type.to_owned(),
        size_bytes: bytes.len() as u64,
        created_at,
    })
}

/// An asset's metadata plus who uploaded it.
pub struct StoredAsset {
    pub asset: Asset,
    pub owner_id: Option<String>,
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<StoredAsset, AssetError> {
    let row = sqlx::query(
        "SELECT id, campaign_id, owner_id, content_type, size_bytes, created_at
         FROM assets WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AssetError::NotFound)?;
    Ok(StoredAsset {
        asset: Asset {
            id: row.try_get("id")?,
            campaign_id: row.try_get("campaign_id")?,
            content_type: row.try_get("content_type")?,
            size_bytes: u64::try_from(row.try_get::<i64, _>("size_bytes")?).unwrap_or(0),
            created_at: row.try_get("created_at")?,
        },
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
    Ok(visible)
}

pub async fn read(dir: &Path, id: &str) -> Result<Vec<u8>, AssetError> {
    match tokio::fs::read(file(dir, id)).await {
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
        if !known.contains(&name) {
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
