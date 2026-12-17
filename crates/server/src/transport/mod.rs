//! Transport layer: HTTP routes, (later) WebSocket handling and static file serving.
//! No game logic lives here (ARCHITECTURE.md §4.2).

pub mod api;
pub mod campaigns;
pub mod compendium;
pub mod error;
pub mod web;
