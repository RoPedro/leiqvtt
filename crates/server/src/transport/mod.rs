//! Transport layer: HTTP routes, WebSocket handling and static file serving.
//! No game logic lives here (ARCHITECTURE.md §4.2).

pub mod api;
pub mod assets;
pub mod auth;
pub mod campaigns;
pub mod compendium;
pub mod documents;
pub mod error;
pub mod invites;
pub mod scenes;
pub mod sheets;
pub mod web;
pub mod ws;
