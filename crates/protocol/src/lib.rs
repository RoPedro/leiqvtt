//! Wire types for leiqvtt's `/api/v1`: REST DTOs and WebSocket messages.
//!
//! This crate is the single source of truth for the protocol (AGENTS.md rule 1).
//! TypeScript bindings are generated from it with ts-rs: run `just gen`.

mod campaign;
mod compendium;
mod error;
mod health;
mod roll;

pub use campaign::{
    CAMPAIGN_DESCRIPTION_MAX, CAMPAIGN_NAME_MAX, Campaign, CampaignList, CreateCampaignRequest,
    DistanceUnit, RulesEdition, UpdateCampaignRequest,
};
pub use compendium::{
    CompendiumSource, CompendiumSourceList, CreateUploadRequest, ImportJob, ImportState,
    StartImportRequest, UploadStatus,
};
pub use error::{ApiError, ErrorBody};
pub use health::{HealthResponse, HealthStatus};
pub use roll::{
    ROLL_COUNT_MAX, ROLL_MODIFIER_MAX, ROLL_SIDES_MAX, RollRequest, RollResult, RollVisibility,
};

/// Major protocol version. Also appears in the URL prefix (`/api/v1`).
pub const PROTOCOL_VERSION: u32 = 1;
