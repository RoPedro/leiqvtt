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
//! Live ([`crate::ServerFrame`]): `welcome` carries the list and the scene being viewed. Then
//! `scenes_changed` replaces the list, `scene_opened` replaces the viewed scene,
//! `scene_event` changes it, and `scene_access` says whether it is read-only.
//!
//! **Read-only:** players change nothing in a scene unless the GM is connected and viewing
//! that same scene.
//!
//! Errors: `scene_not_found` (404; also for scenes the caller may not see),
//! `scene_name_required`, `scene_name_too_long`, `scene_order_invalid`,
//! `scene_targets_invalid` (422), `undo_empty`, `undo_conflict` (409), `forbidden`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest scene name, in characters.
pub const SCENE_NAME_MAX: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Scene {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    /// Players may open public scenes themselves.
    pub public: bool,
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

/// The scene a connection is viewing, whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SceneSnapshot {
    pub scene: Scene,
    /// The scene's latest change included here. Ignore `scene_event`s up to this one.
    #[ts(type = "number")]
    pub seq: i64,
    /// The viewer may not change anything here for now.
    pub read_only: bool,
}

/// A change to the scene being viewed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum SceneEvent {
    /// Its name or whether it is public.
    SceneChanged { scene: Scene },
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
        };
        let scene_json = json!({"id": "s", "campaign_id": "c", "name": "Vila", "public": true});
        for (frame, json) in [
            (
                ServerFrame::SceneOpened {
                    snapshot: Some(SceneSnapshot {
                        scene: scene.clone(),
                        seq: 7,
                        read_only: true,
                    }),
                },
                json!({"type": "scene_opened", "data": {"snapshot":
                    {"scene": scene_json, "seq": 7, "read_only": true}}}),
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
                            }),
                        }),
                    },
                },
                json!({"type": "scenes_changed", "data": {"scenes": {
                    "scenes": [scene_json], "current_scene_id": "s", "home_scene_id": null,
                    "gm": {"players": [], "undo": {"action": "reordered", "scene_name": null}}}}}),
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
}
