//! Wire types for leiqvtt's `/api/v1`: REST DTOs and WebSocket messages.
//!
//! This crate is the single source of truth for the protocol (AGENTS.md rule 1).
//! TypeScript bindings are generated from it with ts-rs: run `just gen`.

mod actor;
mod asset;
mod auth;
mod campaign;
mod chat;
mod compendium;
mod document;
mod error;
mod health;
mod invite;
mod roll;
mod scene;
mod sheet;
mod sheet_action;
mod sheet_background;
mod sheet_feature;
mod sheet_hit_points;
mod sheet_race;

pub use actor::{ActorKind, ActorList, ActorSummary};
pub use asset::{
    ASSET_NAME_MAX, ASSET_SIDE_MAX, ASSET_SIZE_MAX, Asset, AssetList, LIBRARY_ASSET_SIZE_MAX,
    PLAYER_ASSET_SIDE_MAX,
};
pub use auth::{
    DISPLAY_NAME_MAX, GameChoice, LoginRequest, LoginResponse, PASSWORD_MAX, PASSWORD_MIN, Player,
    PlayerList, Session, USERNAME_MAX, USERNAME_MIN, UpdateProfileRequest, User, UserRole,
};
pub use campaign::{
    CAMPAIGN_DESCRIPTION_MAX, CAMPAIGN_NAME_MAX, Campaign, CampaignList, CreateCampaignRequest,
    DistanceUnit, RulesEdition, TEMPORARY_REVEAL_SECONDS, TEMPORARY_REVEAL_SECONDS_DEFAULT,
    UpdateCampaignRequest,
};
pub use chat::{
    CHAT_HISTORY_LIMIT, CHAT_TEXT_MAX, ChatAuthor, ChatBody, ChatEntry, ChatHistory, ClientFrame,
    SendChatRequest, ServerFrame,
};
pub use compendium::{
    COMPENDIUM_PAGE_MAX, ClassLevel, CompendiumEntry, CompendiumEntrySummary, CompendiumSearch,
    CompendiumSource, CompendiumSourceList, CreateUploadRequest, ImportJob, ImportState,
    StartImportRequest, UploadStatus,
};
pub use document::{
    AssignDocumentRequest, CreateDocumentRequest, DOCUMENT_TEXT_MAX, DOCUMENT_TITLE_MAX, Document,
    DocumentList, DocumentSummary, DocumentVisibility, RevealMode, RevealRequest,
    UpdateDocumentRequest,
};
pub use error::{ApiError, ErrorBody};
pub use health::{HealthResponse, HealthStatus};
pub use invite::{
    CreateInviteRequest, INVITE_USES_MAX, Invite, InviteExpiry, InviteInfo, InviteList,
    RegisterRequest,
};
pub use roll::{
    ROLL_COUNT_MAX, ROLL_MODIFIER_MAX, ROLL_SIDES_MAX, RollRequest, RollResult, RollVisibility,
};
pub use scene::{
    CreateSceneRequest, DeleteSceneImagesRequest, ImageOrder, ImageSource, MoveToSceneRequest,
    OrderScenesRequest, PlaceImageRequest, SCENE_IMAGES_MAX, SCENE_NAME_MAX, Scene, SceneEdit,
    SceneEvent, SceneGmInfo, SceneGrid, SceneImage, SceneImageChange, SceneImages, SceneLayer,
    SceneList, ScenePlayer, SceneRect, SceneSnapshot, SceneUndo, SceneUndoAction, SceneUndoExpiry,
    UpdateSceneImagesRequest, UpdateSceneRequest,
};
pub use sheet::{
    ABILITY_SCORE_MAX, ABILITY_SCORE_MIN, AbilityScoreChange, CHARACTER_LEVEL_MAX, RollLabel,
    SaveProficiencyChange, Sheet, SheetAbility, SheetAbilityValue, SheetAlignment, SheetCheck,
    SheetProficiency, SheetRollRequest, SheetSkill, SheetSkillValue, SkillProficiencyChange,
    UpdateSheetRequest,
};
pub use sheet_action::{
    SHEET_DAMAGE_PARTS_MAX, SheetAction, SheetActionAbility, SheetActionCard,
    SheetActionDefinition, SheetActionDraftRequest, SheetActionKind, SheetActionRollRequest,
    SheetActionSave, SheetActionSource, SheetAttack, SheetAttackRoll, SheetDamage, SheetDamageRoll,
    SheetDamageType, SheetDiceResult, SheetLevelDice, SheetSaveCall, SheetSaveDc,
};
pub use sheet_background::SetSheetBackgroundRequest;
pub use sheet_feature::{
    SetSheetClassRequest, SheetClassInfo, SheetFeature, SheetFeatureAction,
    SheetFeatureActionChoice, SheetFeatureGiver, SheetFeatureRef, SheetFeatureStatus,
    SheetFeatureText, SheetFeatures, UpdateSheetFeatureRequest,
};
pub use sheet_hit_points::{
    SheetDeathSaves, SheetDeathSavesChange, SheetHitPoints, SheetHitPointsChange,
    SheetHitPointsEntry,
};
pub use sheet_race::{
    CompendiumRace, CompendiumRaceList, SetSheetRaceRequest, SheetGrant, SheetGrantChoice,
    SheetGrantKind, SheetGrantLine,
};

/// Major protocol version. Also appears in the URL prefix (`/api/v1`).
pub const PROTOCOL_VERSION: u32 = 1;
