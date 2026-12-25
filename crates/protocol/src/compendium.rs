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

/// How many entries one compendium search returns at most.
pub const COMPENDIUM_PAGE_MAX: u32 = 100;

/// `GET /api/v1/campaigns/{id}/compendium?q=&kinds=&all_editions=&by_book=&offset=&limit=`: the
/// compendium as this game shows it to the caller (docs/TODO.md §1, "Compendium
/// visibility"). `q` searches names and text; without it, entries are listed by name.
/// `kinds` is a comma-separated list of kind codes (`spell,feat`). `all_editions=true`
/// is the caller's own "show all editions" choice. `by_book=true` lists book by book, then
/// by name: by release date, oldest first in a 2014 game and newest first when 2024 content
/// shows (the 2024 Player's Handbook before all), with other franchises last; a search by
/// `q` ignores it. Content the game hides isn't listed, and reading it answers `compendium_entry_not_found` (404).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumSearch {
    pub entries: Vec<CompendiumEntrySummary>,
    /// Whether more entries match after these (ask again with a larger `offset`).
    pub more: bool,
}

/// A class (or subclass) and the level it gains a feature at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClassLevel {
    pub class_name: String,
    pub class_source: String,
    /// The subclass's short name, for a subclass feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subclass: Option<String>,
    pub level: i32,
}

/// One line of a compendium list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumEntrySummary {
    /// For a class or subclass feature: the level it's gained at, which tells apart the
    /// features of one name ("Ability Score Improvement" at 4, 8, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub level: Option<i32>,
    /// Kind code: `spell`, `monster`, `item`, `class_feature`, …
    pub kind: String,
    /// Stable id within its kind, for example `fireball|phb`. Read the entry with
    /// `GET /api/v1/campaigns/{id}/compendium/{kind}/{key}`.
    pub key: String,
    pub name: String,
    /// Source code, for example `PHB`.
    pub source: String,
}

/// `GET /api/v1/campaigns/{id}/compendium/{kind}/{key}`: one entry, as imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumEntry {
    pub kind: String,
    pub key: String,
    pub name: String,
    pub source: String,
    /// The source's full name, for example "Player's Handbook (2014)".
    pub source_name: String,
    pub page: Option<i32>,
    /// The entry in 5etools' own format: text with `{@tag …}` links, and its fields.
    #[ts(type = "Record<string, unknown>")]
    pub data: serde_json::Value,
    /// The entries this one is made of, so it can be shown whole: a class's features, a
    /// subclass's features, and the features those point at. Hidden ones are left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub included: Option<Vec<CompendiumEntry>>,
    /// For a feature several classes share ("Ability Score Improvement"): who gains it,
    /// and at which levels. Absent when only one class (at one level) does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class_levels: Option<Vec<ClassLevel>>,
    /// For a class: its subclasses this viewer may see, book by book (as `by_book`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subclasses: Option<Vec<CompendiumEntrySummary>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compendium_entry_json_round_trip() -> Result<(), serde_json::Error> {
        let entry = CompendiumEntry {
            kind: "spell".into(),
            key: "test bolt|tst".into(),
            name: "Test Bolt".into(),
            source: "TST".into(),
            source_name: "Test Book".into(),
            page: Some(12),
            data: json!({"name": "Test Bolt", "level": 1}),
            included: None,
            class_levels: None,
            subclasses: None,
        };
        let value = serde_json::to_value(&entry)?;
        assert_eq!(value["data"]["level"], 1);
        assert_eq!(serde_json::from_value::<CompendiumEntry>(value)?, entry);
        let search = CompendiumSearch {
            entries: vec![CompendiumEntrySummary {
                kind: "spell".into(),
                key: "test bolt|tst".into(),
                name: "Test Bolt".into(),
                source: "TST".into(),
                level: None,
            }],
            more: false,
        };
        assert_eq!(
            serde_json::from_value::<CompendiumSearch>(serde_json::to_value(&search)?)?,
            search
        );
        Ok(())
    }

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
