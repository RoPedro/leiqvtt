//! Pure game domain for leiqvtt: entities, commands → events, validation and permissions.
//!
//! This crate must stay free of I/O, async runtimes, clocks and RNGs (AGENTS.md rule 6)
//! and must compile to `wasm32-unknown-unknown`. Content arrives in milestone M2.
