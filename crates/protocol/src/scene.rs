//! Scenes: the maps of a game, and who is looking at which (docs/TODO.md §3.4).
//!
//! Under `/campaigns/{id}/scenes`:
//!
//! - `GET /` → [`SceneList`] (what the caller may see)
//! - `POST /` with [`CreateSceneRequest`] → [`Scene`] (201): GM
//! - `PATCH /{scene_id}` with [`UpdateSceneRequest`] → [`Scene`]: GM
//! - `DELETE /{scene_id}` → 204: GM
//! - `POST /{scene_id}/duplicate` → [`Scene`] (201): GM; the copy starts private
//! - `POST /order` with [`OrderScenesRequest`] → 204: GM
//! - `POST /{scene_id}/move` with [`MoveToSceneRequest`] → 204: GM; players go to a scene
//! - `POST /{scene_id}/view` → 204: opens a scene for the caller. The GM may open any; a
//!   player, a public one or the one the GM put them in
//! - `POST /undo` → 204: undoes the caller's latest change to the scenes (GM). Moving players
//!   and opening a scene aren't changes to a scene and can't be undone.
//!
//! Inside a scene (GM), under `/{scene_id}`:
//!
//! - `POST /images` with [`PlaceImageRequest`] → [`SceneImage`] (201)
//! - `PATCH /images` with [`UpdateSceneImagesRequest`] → [`SceneImages`]: one or several,
//!   all or none
//! - `POST /images/delete` with [`DeleteSceneImagesRequest`] → 204: likewise
//! - `POST /undo` → 204: undoes the caller's latest change inside this scene (its images and
//!   grid). What one request changed is one step. Each scene has its own history, apart from the list's.
//!
//! Live ([`crate::ServerFrame`]): `welcome` carries the list and the scene being viewed. Then
//! `scenes_changed` replaces the list, `scene_opened` replaces the viewed scene,
//! `scene_event` changes it, `scene_access` says whether it is read-only, and `scene_undo`
//! what the GM can undo in it.
//!
//! **Read-only:** players change nothing in a scene unless the GM is connected and viewing
//! that same scene.
//!
//! Errors: `scene_not_found` (404; also for scenes the caller may not see),
//! `scene_name_required`, `scene_name_too_long`, `scene_order_invalid`,
//! `scene_targets_invalid`, `scene_grid_invalid`, `scene_rect_invalid`,
//! `document_image_missing` (422), `scene_image_not_found`, `asset_not_found`,
//! `document_not_found` (404), `scene_image_locked`, `scene_full`, `undo_empty`,
//! `undo_conflict`, `undo_scene_in_use` (409: a scene with images isn't uncreated; delete it
//! instead), `forbidden`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest scene name, in characters.
pub const SCENE_NAME_MAX: usize = 80;
/// Most images in a scene.
pub const SCENE_IMAGES_MAX: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Scene {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    /// Players may open public scenes themselves.
    pub public: bool,
    #[serde(default)]
    pub grid: SceneGrid,
}

/// How the grid's lines look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneGrid {
    /// `#rrggbb`, lowercase.
    pub color: String,
    /// 0 (invisible) to 100.
    pub opacity: u8,
}

impl Default for SceneGrid {
    fn default() -> Self {
        Self {
            color: "#ffffff".to_owned(),
            opacity: 10,
        }
    }
}

/// A place on a scene, in grid cells: x grows to the right and y down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// From bottom to top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SceneLayer {
    Map,
    Tokens,
}

/// An image on a scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneImage {
    pub id: String,
    pub asset_id: String,
    pub layer: SceneLayer,
    /// Drawn from the lowest to the highest within a layer; by id where equal.
    #[ts(type = "number")]
    pub z: i64,
    pub rect: SceneRect,
    /// Only unlocking it is allowed.
    pub locked: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneList {
    /// In the GM's order. A player gets the public ones and the one the GM put them in.
    pub scenes: Vec<Scene>,
    /// The scene the caller is viewing.
    pub current_scene_id: Option<String>,
    /// Where the GM put this player: the scene they can always return to. For the GM, where
    /// the party is.
    pub home_scene_id: Option<String>,
    /// GM only: `None` for everyone else.
    pub gm: Option<SceneGmInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneGmInfo {
    /// Every player, by name, with the scene they are viewing.
    pub players: Vec<ScenePlayer>,
    /// What `POST …/undo` would undo.
    pub undo: Option<SceneUndo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ScenePlayer {
    pub user_id: String,
    pub display_name: String,
    pub scene_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneUndo {
    pub action: SceneUndoAction,
    /// The scene it is about; missing for `reordered`.
    pub scene_name: Option<String>,
    /// For `deleted`: the time to undo it. Then the scene is erased for good.
    #[serde(default)]
    pub expires: Option<SceneUndoExpiry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneUndoExpiry {
    /// What was left of it when this was sent.
    #[ts(type = "number")]
    pub left_ms: u64,
    #[ts(type = "number")]
    pub total_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SceneUndoAction {
    Created,
    Duplicated,
    Renamed,
    Published,
    Unpublished,
    Reordered,
    Deleted,
}

/// The latest change inside a scene that its author can undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SceneEdit {
    ImagePlaced,
    /// Moved or resized.
    ImageMoved,
    /// Brought to the front or sent to the back.
    ImageReordered,
    ImageLocked,
    ImageUnlocked,
    ImageDeleted,
    GridChanged,
}

/// The scene a connection is viewing, whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneSnapshot {
    pub scene: Scene,
    /// The scene's latest change included here. Ignore `scene_event`s up to this one.
    #[ts(type = "number")]
    pub seq: i64,
    /// The viewer may not change anything here for now.
    pub read_only: bool,
    #[serde(default)]
    pub images: Vec<SceneImage>,
    /// GM only: what `POST …/{scene_id}/undo` would undo.
    #[serde(default)]
    pub undo: Option<SceneEdit>,
}

/// A change to the scene being viewed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum SceneEvent {
    /// Its name, its grid or whether it is public.
    SceneChanged {
        scene: Scene,
    },
    /// Images were placed or changed.
    ImagesChanged {
        images: Vec<SceneImage>,
    },
    ImagesRemoved {
        image_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSceneRequest {
    /// 1 to [`SCENE_NAME_MAX`] characters after trimming.
    pub name: String,
}

/// Only the fields present change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSceneRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub public: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub grid: Option<SceneGrid>,
}

/// What to place on a scene. The server decides its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum ImageSource {
    /// An image of the library: on the map layer, 70 pixels per cell.
    Asset { asset_id: String },
    /// A document's image: on the tokens layer, in one cell.
    Document { document_id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlaceImageRequest {
    pub source: ImageSource,
    /// Where its center goes, in grid cells.
    pub x: f64,
    pub y: f64,
    /// Exactly there, instead of the closest place on the grid.
    #[serde(default)]
    pub free: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImageOrder {
    Front,
    Back,
}

/// Only the fields present change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneImageChange {
    pub image_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rect: Option<SceneRect>,
    /// Within its layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub order: Option<ImageOrder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locked: Option<bool>,
}

/// Every scene of the game exactly once, in the new order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OrderScenesRequest {
    pub scene_ids: Vec<String>,
}

/// `POST …/move`. Without `user_ids` the whole party moves, the GM included, and whoever was
/// elsewhere joins it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MoveToSceneRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_ids: Option<Vec<String>>,
}

/// Applied in order: bringing several to the front keeps the last one on top.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSceneImagesRequest {
    pub changes: Vec<SceneImageChange>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DeleteSceneImagesRequest {
    pub image_ids: Vec<String>,
}

/// The images a request was about, as they are now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneImages {
    pub images: Vec<SceneImage>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ServerFrame;
    use serde_json::json;

    #[test]
    fn scene_frames_round_trip() -> Result<(), serde_json::Error> {
        let scene = Scene {
            id: "s".into(),
            campaign_id: "c".into(),
            name: "Vila".into(),
            public: true,
            grid: SceneGrid::default(),
        };
        let image = SceneImage {
            id: "i".into(),
            asset_id: "a".into(),
            layer: SceneLayer::Tokens,
            z: -2,
            rect: SceneRect {
                x: 1.5,
                y: -2.0,
                width: 1.0,
                height: 0.5,
            },
            locked: false,
        };
        let image_json = json!({"id": "i", "asset_id": "a", "layer": "tokens", "z": -2,
            "rect": {"x": 1.5, "y": -2.0, "width": 1.0, "height": 0.5}, "locked": false});
        let scene_json = json!({"id": "s", "campaign_id": "c", "name": "Vila", "public": true,
            "grid": {"color": "#ffffff", "opacity": 10}});
        for (frame, json) in [
            (
                ServerFrame::SceneOpened {
                    snapshot: Some(SceneSnapshot {
                        scene: scene.clone(),
                        seq: 7,
                        read_only: true,
                        images: vec![image.clone()],
                        undo: Some(SceneEdit::ImageMoved),
                    }),
                },
                json!({"type": "scene_opened", "data": {"snapshot":
                    {"scene": scene_json, "seq": 7, "read_only": true,
                     "images": [image_json], "undo": "image_moved"}}}),
            ),
            (
                ServerFrame::SceneEvent {
                    scene_id: "s".into(),
                    seq: 8,
                    event: SceneEvent::SceneChanged {
                        scene: scene.clone(),
                    },
                },
                json!({"type": "scene_event", "data": {"scene_id": "s", "seq": 8, "event":
                    {"type": "scene_changed", "data": {"scene": scene_json}}}}),
            ),
            (
                ServerFrame::SceneEvent {
                    scene_id: "s".into(),
                    seq: 9,
                    event: SceneEvent::ImagesChanged {
                        images: vec![image],
                    },
                },
                json!({"type": "scene_event", "data": {"scene_id": "s", "seq": 9, "event":
                    {"type": "images_changed", "data": {"images": [image_json]}}}}),
            ),
            (
                ServerFrame::SceneUndo {
                    scene_id: "s".into(),
                    undo: None,
                },
                json!({"type": "scene_undo", "data": {"scene_id": "s", "undo": null}}),
            ),
            (
                ServerFrame::ScenesChanged {
                    scenes: SceneList {
                        scenes: vec![scene],
                        current_scene_id: Some("s".into()),
                        home_scene_id: None,
                        gm: Some(SceneGmInfo {
                            players: vec![],
                            undo: Some(SceneUndo {
                                action: SceneUndoAction::Reordered,
                                scene_name: None,
                                expires: Some(SceneUndoExpiry {
                                    left_ms: 1500,
                                    total_ms: 15000,
                                }),
                            }),
                        }),
                    },
                },
                json!({"type": "scenes_changed", "data": {"scenes": {
                    "scenes": [scene_json], "current_scene_id": "s", "home_scene_id": null,
                    "gm": {"players": [], "undo": {"action": "reordered", "scene_name": null, "expires": {"left_ms": 1500, "total_ms": 15000}}}}}}),
            ),
        ] {
            assert_eq!(serde_json::to_value(&frame)?, json);
            assert_eq!(serde_json::from_value::<ServerFrame>(json)?, frame);
        }
        Ok(())
    }

    #[test]
    fn everyone_is_the_default_move() -> Result<(), serde_json::Error> {
        let all: MoveToSceneRequest = serde_json::from_value(json!({}))?;
        assert_eq!(all.user_ids, None);
        assert_eq!(serde_json::to_value(all)?, json!({}));
        Ok(())
    }

    #[test]
    fn image_requests_round_trip() -> Result<(), serde_json::Error> {
        let json = json!({"source": {"type": "document", "data": {"document_id": "d"}},
            "x": 0.5, "y": 1.0});
        let place: PlaceImageRequest = serde_json::from_value(json)?;
        assert!(!place.free);
        assert_eq!(
            serde_json::from_value::<PlaceImageRequest>(serde_json::to_value(&place)?)?,
            place
        );
        let json = json!({"changes": [{"image_id": "i", "order": "back"}]});
        let update: UpdateSceneImagesRequest = serde_json::from_value(json.clone())?;
        assert_eq!(update.changes[0].order, Some(ImageOrder::Back));
        assert_eq!(serde_json::to_value(update)?, json);
        let json = json!({"image_ids": ["i"]});
        let delete: DeleteSceneImagesRequest = serde_json::from_value(json.clone())?;
        assert_eq!(serde_json::to_value(delete)?, json);
        Ok(())
    }
}
