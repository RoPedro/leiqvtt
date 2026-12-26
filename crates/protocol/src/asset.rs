//! Images (docs/TODO.md §9): the game's library, and the images of documents.
//!
//! - `GET /campaigns/{id}/assets` → [`AssetList`]: the library, newest first. The GM sees
//!   all of it, a player only what they uploaded.
//! - `POST /campaigns/{id}/assets` with the raw image as the body (PNG, JPEG or WebP) →
//!   [`Asset`] (201). Query parameters:
//!   - `name`: the file's name, to show in the library (cut to [`ASSET_NAME_MAX`]).
//!   - `document_id`: the image is for this document and stays out of the library. The GM,
//!     or the document's owner; at most [`ASSET_SIZE_MAX`] bytes. Attach it to the document
//!     afterwards with `image_asset_id`.
//!   - Without `document_id` it goes to the library: GM only, at most
//!     [`LIBRARY_ASSET_SIZE_MAX`] bytes.
//! - `DELETE /campaigns/{id}/assets/{asset_id}` → 204: removes it from the library. GM only.
//! - `GET /assets/{asset_id}` → the bytes, for the GM, who uploaded it, and members who may
//!   see a document using it.
//! - `GET /assets/{asset_id}/thumbnail` → a small WebP, for the same people. Only library
//!   images have one.
//!
//! Each side is at most [`ASSET_SIDE_MAX`] pixels, or [`PLAYER_ASSET_SIDE_MAX`] when a
//! player uploads it.
//!
//! Errors: `asset_not_found` (404), `asset_in_use` (409), `asset_too_large` (413),
//! `asset_type_unsupported` (415), `asset_dimensions_too_large` (422), `forbidden` (403).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Largest image upload for a document, in bytes (10 MB).
pub const ASSET_SIZE_MAX: usize = 10_000_000;
/// Largest image upload for the library, in bytes (50 MB).
pub const LIBRARY_ASSET_SIZE_MAX: usize = 50_000_000;
/// Longest side of an image, in pixels.
pub const ASSET_SIDE_MAX: u32 = 8192;
/// Longest side of an image uploaded by a player, in pixels: they don't upload maps.
pub const PLAYER_ASSET_SIDE_MAX: u32 = 4096;
/// Longest image name, in characters.
pub const ASSET_NAME_MAX: usize = 120;

/// An uploaded image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Asset {
    pub id: String,
    pub campaign_id: String,
    /// The uploaded file's name; empty when it wasn't given.
    #[serde(default)]
    pub name: String,
    /// `image/png`, `image/jpeg` or `image/webp`, detected from the bytes.
    pub content_type: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// In pixels, as displayed. `None` for images uploaded before sizes were recorded.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    pub created_at: String,
}

/// The library images the caller may see, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AssetList {
    pub assets: Vec<Asset>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asset_list_round_trip() -> Result<(), serde_json::Error> {
        let list = AssetList {
            assets: vec![Asset {
                id: "a".into(),
                campaign_id: "c".into(),
                name: "vila.webp".into(),
                content_type: "image/webp".into(),
                size_bytes: 12,
                width: Some(4096),
                height: None,
                created_at: "2026-12-26T00:00:00.000Z".into(),
            }],
        };
        let value = serde_json::to_value(&list)?;
        assert_eq!(value["assets"][0]["width"], 4096);
        assert_eq!(value["assets"][0]["height"], json!(null));
        assert_eq!(serde_json::from_value::<AssetList>(value)?, list);
        Ok(())
    }
}
