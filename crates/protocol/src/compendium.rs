//! Compendium import and sources (docs/TODO.md §1, "Import pipeline").
//!
//! Upload flow, built for big files and flaky connections:
//! 1. `POST /compendium/uploads` with [`CreateUploadRequest`] → [`UploadStatus`].
//! 2. `PUT /compendium/uploads/{upload_id}?offset=N` with raw bytes
//!    (`application/octet-stream`, at most `chunk_size_max`) → [`UploadStatus`].
//!    `offset` must equal `received_bytes`; after a dropped connection,
//!    `GET /compendium/uploads/{upload_id}` says where to resume.
//! 3. `POST /compendium/uploads/{upload_id}/import` with [`StartImportRequest`] →
//!    [`ImportJob`] (202). The import runs in the background; the upload is deleted when
//!    it ends, whether it succeeded or failed.
//! 4. `GET /compendium/imports/{job_id}` → [`ImportJob`] until `state` is `done` or `failed`.
//!
//! `DELETE /compendium/uploads/{upload_id}` cancels an upload.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ErrorBody;

/// `POST /api/v1/compendium/uploads`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateUploadRequest {
    /// Original file name, for display only. Must end in `.zip`.
    pub file_name: String,
    /// Total size of the file in bytes.
    #[ts(type = "number")]
    pub size_bytes: u64,
}

/// An upload in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UploadStatus {
    pub upload_id: String,
    pub file_name: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// Bytes stored so far: the `offset` of the next chunk.
    #[ts(type = "number")]
    pub received_bytes: u64,
    /// Largest chunk the server accepts in one request.
    #[ts(type = "number")]
    pub chunk_size_max: u64,
}

/// `POST /api/v1/compendium/uploads/{upload_id}/import`
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StartImportRequest {
    /// Source codes to import (case-insensitive), for example `["MM", "XPHB"]`.
    /// Empty or missing: every source in the file.
    #[serde(default)]
    pub sources: Vec<String>,
}

/// A background import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportJob {
    pub job_id: String,
    pub state: ImportState,
    /// Sources to store; known once reading is done.
    pub sources_total: u32,
    pub sources_done: u32,
    /// Source being stored right now.
    pub current_source: Option<String>,
    #[ts(type = "number")]
    pub entries_stored: u64,
    /// Entries skipped or partly understood (details are in the server log).
    pub warnings: u32,
    /// Files in the upload no entry came from: lore, other VTTs' automation, book text and
    /// 5etools' site tools (counted per reason in the server log).
    #[serde(default)]
    pub skipped_files: u32,
    /// Of `skipped_files`, those the importer doesn't recognize at all. Non-zero means the
    /// upload may hold content this server version can't read yet.
    #[serde(default)]
    pub unrecognized_files: u32,
    /// Sources (counted in `sources_done`) left untouched because they were already stored
    /// with the same content: re-importing the same data writes nothing.
    #[serde(default)]
    pub sources_unchanged: u32,
    /// Set when `state` is `failed`. Codes: `not_5etools`, `invalid_zip`, `internal`.
    pub error: Option<ErrorBody>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportState {
    /// Reading and converting the file.
    Reading,
    /// Writing to the database, one source at a time.
    Storing,
    Done,
    Failed,
}

/// `GET /api/v1/compendium/sources`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumSourceList {
    pub sources: Vec<CompendiumSource>,
}

/// An imported book, adventure or homebrew collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumSource {
    /// Source code, for example `MM`. `DELETE /api/v1/compendium/sources/{id}` removes it.
    pub id: String,
    pub name: String,
    /// `core`, `supplement`, `setting`, `adventure`, … when known.
    pub group: Option<String>,
    #[ts(type = "number")]
    pub entries: u64,
    /// RFC 3339 UTC.
    pub imported_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn import_job_json_round_trip() -> Result<(), serde_json::Error> {
        let job = ImportJob {
            job_id: "0190abcd-0000-7000-8000-000000000000".into(),
            state: ImportState::Storing,
            sources_total: 3,
            sources_done: 1,
            current_source: Some("MM".into()),
            entries_stored: 450,
            warnings: 0,
            skipped_files: 12,
            unrecognized_files: 0,
            sources_unchanged: 0,
            error: None,
        };
        let value = serde_json::to_value(&job)?;
        assert_eq!(value["state"], "storing");
        assert_eq!(value["error"], serde_json::Value::Null);
        assert_eq!(serde_json::from_value::<ImportJob>(value)?, job);

        let request: StartImportRequest = serde_json::from_value(json!({}))?;
        assert!(request.sources.is_empty());
        let upload: CreateUploadRequest =
            serde_json::from_value(json!({"file_name": "a.zip", "size_bytes": 10}))?;
        assert_eq!(upload.size_bytes, 10);
        Ok(())
    }
}
