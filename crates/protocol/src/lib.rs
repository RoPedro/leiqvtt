//! Wire types for leiqvtt's `/api/v1`: REST DTOs and WebSocket messages.
//!
//! This crate is the single source of truth for the protocol (AGENTS.md rule 1).
//! TypeScript bindings are generated from it with ts-rs: run `just gen`.

mod compendium;
mod error;
mod health;

pub use compendium::{
    CompendiumSource, CompendiumSourceList, CreateUploadRequest, ImportJob, ImportState,
    StartImportRequest, UploadStatus,
};
pub use error::{ApiError, ErrorBody};
pub use health::{HealthResponse, HealthStatus};

/// Major protocol version. Also appears in the URL prefix (`/api/v1`).
pub const PROTOCOL_VERSION: u32 = 1;
