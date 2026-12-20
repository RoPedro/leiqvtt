//! Compendium import and storage (docs/TODO.md §1). Parsing lives in the pure
//! `leiqvtt-compendium` crate; this module reads the files and writes SQLite.

pub mod browse;
pub mod files;
pub mod imports;
pub mod store;
