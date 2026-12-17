//! Compendium data for leiqvtt (docs/TODO.md §1).
//!
//! Importers read an external data format into one format-independent list of
//! [`Entry`] values. The first importer reads the 5etools JSON data folder
//! ([`fivetools::load`]); the server stores the result in SQLite.
//!
//! This crate is pure (AGENTS.md rule 6): it never touches the filesystem. Files are read
//! through the [`DataFiles`] trait, which the server implements for a folder or a ZIP.

pub mod fivetools;
mod tags;

pub use tags::{Token, strip_tags, tokenize};

use serde_json::Value;

/// Read access to an import's files, by path relative to the data root
/// (for 5etools: the `data/` folder), with `/` separators.
pub trait DataFiles {
    /// The file's bytes, or `Ok(None)` when it doesn't exist.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError>;
}

/// A file could not be read (I/O error, size limit, bad archive…).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FilesError(pub String);

/// What kind of thing an entry is. Stored as its `as_str()` code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntryKind {
    Monster,
    Spell,
    Condition,
    Disease,
    Status,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Monster => "monster",
            EntryKind::Spell => "spell",
            EntryKind::Condition => "condition",
            EntryKind::Disease => "disease",
            EntryKind::Status => "status",
        }
    }
}

/// A book, adventure or homebrew collection that entries come from.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMeta {
    /// Source code as used by entries, for example `MM` or `XPHB`.
    pub id: String,
    /// Full name; the code itself when the data doesn't name it (often homebrew).
    pub name: String,
    /// 5etools group (`core`, `supplement`, `setting`, …) or `adventure`.
    pub group: Option<String>,
    /// Publication date (`YYYY-MM-DD`) when known.
    pub published: Option<String>,
}

/// One compendium entry, ready to store.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    pub source: String,
    pub page: Option<i64>,
    /// The entry after inheritance (`_copy`) is resolved: what clients render.
    pub data: Value,
    /// The entry exactly as in the file, when it differs from `data` (it used `_copy`).
    /// Kept so entries can be re-processed later without the original files.
    pub original: Option<Value>,
    /// Plain text (tags stripped) for full-text search.
    pub search_text: String,
    pub details: Details,
}

impl Entry {
    /// Stable identity, `name|source` in lower case. Tokens and links refer to entries by
    /// kind + key, so re-importing a newer version of the data keeps them working.
    pub fn key(&self) -> String {
        entry_key(&self.name, &self.source)
    }
}

pub fn entry_key(name: &str, source: &str) -> String {
    format!(
        "{}|{}",
        name.trim().to_lowercase(),
        source.trim().to_lowercase()
    )
}

/// Searchable, filterable fields per kind (stored in their own SQLite tables).
#[derive(Debug, Clone, PartialEq)]
pub enum Details {
    Monster(MonsterDetails),
    Spell(SpellDetails),
    None,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonsterDetails {
    /// Challenge rating as a number (1/4 = 0.25); `None` when unknown or custom.
    pub cr: Option<f64>,
    pub cr_text: Option<String>,
    /// Size letter: T, S, M, L, H or G (the first one when several are listed).
    pub size: Option<String>,
    pub creature_type: Option<String>,
    pub ac: Option<i64>,
    pub hp_average: Option<i64>,
    pub hp_formula: Option<String>,
    pub speed_walk: Option<i64>,
    pub passive_perception: Option<i64>,
    /// Vision ranges in feet, for token vision (docs/TODO.md §3.2).
    pub darkvision: Option<i64>,
    pub blindsight: Option<i64>,
    pub tremorsense: Option<i64>,
    pub truesight: Option<i64>,
    pub is_npc: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpellDetails {
    /// 0 for cantrips.
    pub level: i64,
    /// School letter (A, C, D, E, V, I, N, T…).
    pub school: Option<String>,
    pub ritual: bool,
    pub concentration: bool,
    /// Classes whose spell list includes the spell.
    pub classes: Vec<SpellClass>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpellClass {
    pub name: String,
    pub source: String,
}

/// Something the importer skipped or could not fully understand. The rest still imports.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub file: String,
    /// `name|source` of the entry, when the warning is about one entry.
    pub entry: Option<String>,
    pub message: String,
}

/// Everything read from one import.
#[derive(Debug, Default)]
pub struct Catalog {
    pub sources: Vec<SourceMeta>,
    pub entries: Vec<Entry>,
    pub warnings: Vec<Warning>,
}
