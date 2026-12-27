//! Scenes (docs/TODO.md §3.4, protocol `scene` module): the list, who is viewing which, the
//! read-only rule, and undo.
//!
//! Who sees what is decided by [`Board`], a game's scenes and places read at once. The GM
//! sees every scene; a player only the public ones and the one the GM put them in.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use leiqvtt_protocol::{
    CreateSceneRequest, MoveToSceneRequest, OrderScenesRequest, SCENE_IMAGES_MAX, SCENE_NAME_MAX,
    Scene, SceneEvent, SceneGmInfo, SceneGrid, SceneList, ScenePlayer, SceneSnapshot, SceneUndo,
    SceneUndoAction, SceneUndoExpiry, UpdateSceneRequest, User, UserRole,
};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::accounts;
use crate::live::{Hub, LiveEvent};
use crate::scene_images::{self, Edit, Editor};
use crate::undo::UndoLog;
use crate::{assets, documents};

#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    #[error("no such scene")]
    NotFound,
    #[error("the name is empty")]
    NameRequired,
    #[error("scene names are at most {SCENE_NAME_MAX} characters")]
    NameTooLong,
    #[error("the order must list every scene of the game once")]
    OrderInvalid,
    #[error("only players of this game can be moved")]
    TargetsInvalid,
    #[error("nothing to undo")]
    UndoEmpty,
    #[error("this changed again since: it can't be undone")]
    UndoConflict,
    #[error("the grid needs a #rrggbb color and an opacity from 0 to 100")]
    GridInvalid,
    #[error("no such image in this scene")]
    ImageNotFound,
    #[error("the image is locked")]
    ImageLocked,
    #[error("the image would be too small, too large or too far away")]
    RectInvalid,
    #[error("the document has no image")]
    DocumentImageMissing,
    #[error("a scene has at most {SCENE_IMAGES_MAX} images")]
    Full,
    #[error("the scene has images: delete it instead")]
    UndoSceneInUse,
    #[error(transparent)]
    Document(#[from] documents::DocumentError),
    #[error(transparent)]
    Asset(#[from] assets::AssetError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl SceneError {
    pub fn code(&self) -> &'static str {
        match self {
            SceneError::NotFound => "scene_not_found",
            SceneError::NameRequired => "scene_name_required",
            SceneError::NameTooLong => "scene_name_too_long",
            SceneError::OrderInvalid => "scene_order_invalid",
            SceneError::TargetsInvalid => "scene_targets_invalid",
            SceneError::UndoEmpty => "undo_empty",
            SceneError::UndoConflict => "undo_conflict",
            SceneError::GridInvalid => "scene_grid_invalid",
            SceneError::ImageNotFound => "scene_image_not_found",
            SceneError::ImageLocked => "scene_image_locked",
            SceneError::RectInvalid => "scene_rect_invalid",
            SceneError::DocumentImageMissing => "document_image_missing",
            SceneError::Full => "scene_full",
            SceneError::UndoSceneInUse => "undo_scene_in_use",
            SceneError::Document(error) => error.code(),
            SceneError::Asset(error) => error.code(),
            SceneError::Database(_) => "internal",
        }
    }
}

/// A change to the scenes, with what undoing it needs.
#[derive(Debug, Clone)]
pub enum Action {
    Created {
        scene_id: String,
        copy: bool,
    },
    Renamed {
        scene_id: String,
        from: String,
        to: String,
    },
    Published {
        scene_id: String,
        to: bool,
    },
    Reordered {
        from: Vec<String>,
        to: Vec<String>,
    },
    Deleted {
        scene_id: String,
        /// The whole order before, so it comes back where it was.
        order: Vec<String>,
    },
}

/// What each GM can undo. Kept apart: a history per game for the list of scenes, and one per
/// scene for what is inside it.
pub struct SceneUndoLog {
    pub list: UndoLog<Action>,
    pub edits: UndoLog<Edit>,
    /// How long a deleted scene can be brought back.
    pub scene_ttl: Duration,
}

/// How long a deleted scene can be brought back. The web app's button shows this time.
pub const UNDO_SCENE_TTL: Duration = Duration::from_secs(15);

impl Default for SceneUndoLog {
    fn default() -> Self {
        Self {
            list: UndoLog::default(),
            edits: UndoLog::default(),
            scene_ttl: UNDO_SCENE_TTL,
        }
    }
}

impl SceneUndoLog {
    /// Forgets a scene that is gone for good, as if it had never been in the list. What its
    /// deleter did before goes too: a late Ctrl+Z, meant to bring the scene back, would undo
    /// that instead.
    fn forget_scene(&self, gone: &str) {
        self.edits.forget(gone);
        self.list.forget_until(
            |action| matches!(action, Action::Deleted { scene_id, .. } if scene_id == gone),
        );
        self.list.retain(|action| match action {
            Action::Created { scene_id, .. }
            | Action::Renamed { scene_id, .. }
            | Action::Published { scene_id, .. } => scene_id != gone,
            Action::Deleted { scene_id, order } => {
                order.retain(|id| id != gone);
                scene_id != gone
            }
            Action::Reordered { from, to } => {
                from.retain(|id| id != gone);
                to.retain(|id| id != gone);
                from != to
            }
        });
    }
}

fn valid_grid(grid: SceneGrid) -> Result<SceneGrid, SceneError> {
    let color = grid.color.to_ascii_lowercase();
    let hex = color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    if !hex || grid.opacity > 100 {
        return Err(SceneError::GridInvalid);
    }
    Ok(SceneGrid { color, ..grid })
}

fn valid_name(name: &str) -> Result<String, SceneError> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err(SceneError::NameRequired),
        n if n > SCENE_NAME_MAX => Err(SceneError::NameTooLong),
        _ => Ok(name.to_owned()),
    }
}

/// "Vila" → "Vila (2)", or the next free number, within the length limit.
fn copy_name(name: &str, taken: &HashSet<&str>) -> String {
    let base = name
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .map_or(name, |(base, _)| base);
    let mut number = 2;
    loop {
        let suffix = format!(" ({number})");
        let room = SCENE_NAME_MAX - suffix.chars().count();
        let candidate = base.chars().take(room).collect::<String>() + &suffix;
        if !taken.contains(candidate.as_str()) {
            return candidate;
        }
        number += 1;
    }
}

struct SceneRow {
    scene: Scene,
    seq: i64,
    deleted: bool,
}

#[derive(Default)]
struct Place {
    placed: Option<String>,
    viewing: Option<String>,
}

/// A game's scenes (deleted ones included, for undo) and where everyone is.
pub struct Board {
    rows: Vec<SceneRow>,
    party: Option<String>,
    places: HashMap<String, Place>,
}

impl Board {
    pub async fn load(pool: &SqlitePool, campaign_id: &str) -> Result<Self, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT id, campaign_id, name, public, grid_color, grid_opacity, seq, deleted_at IS NOT NULL AS deleted
             FROM scenes WHERE campaign_id = ? ORDER BY position, id",
        )
        .bind(campaign_id)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| {
            Ok(SceneRow {
                scene: Scene {
                    id: row.try_get("id")?,
                    campaign_id: row.try_get("campaign_id")?,
                    name: row.try_get("name")?,
                    public: row.try_get::<i64, _>("public")? != 0,
                    grid: SceneGrid {
                        color: row.try_get("grid_color")?,
                        opacity: row.try_get("grid_opacity")?,
                    },
                },
                seq: row.try_get("seq")?,
                deleted: row.try_get::<i64, _>("deleted")? != 0,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
        let party: Option<Option<String>> =
            sqlx::query_scalar("SELECT party_scene_id FROM campaigns WHERE id = ?")
                .bind(campaign_id)
                .fetch_optional(pool)
                .await?;
        let places = sqlx::query(
            "SELECT user_id, placed_scene_id, viewing_scene_id FROM scene_places
             WHERE campaign_id = ?",
        )
        .bind(campaign_id)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| {
            Ok((
                row.try_get("user_id")?,
                Place {
                    placed: row.try_get("placed_scene_id")?,
                    viewing: row.try_get("viewing_scene_id")?,
                },
            ))
        })
        .collect::<Result<_, sqlx::Error>>()?;
        Ok(Self {
            rows,
            party: party.flatten(),
            places,
        })
    }

    fn live(&self) -> impl Iterator<Item = &SceneRow> {
        self.rows.iter().filter(|row| !row.deleted)
    }

    fn find(&self, id: Option<&str>) -> Option<&SceneRow> {
        self.live().find(|row| Some(row.scene.id.as_str()) == id)
    }

    fn require(&self, id: &str) -> Result<&SceneRow, SceneError> {
        self.find(Some(id)).ok_or(SceneError::NotFound)
    }

    fn order(&self) -> Vec<String> {
        self.live().map(|row| row.scene.id.clone()).collect()
    }

    fn party(&self) -> Option<&SceneRow> {
        self.find(self.party.as_deref())
    }

    /// Where the GM put a player: apart, or with the party.
    fn home(&self, user_id: &str) -> Option<&SceneRow> {
        self.places
            .get(user_id)
            .and_then(|place| self.find(place.placed.as_deref()))
            .or_else(|| self.party())
    }

    /// The scene a player is viewing: a public one they opened, or their home.
    fn player_scene(&self, user_id: &str) -> Option<&SceneRow> {
        self.opened(user_id)
            .filter(|row| row.scene.public)
            .or_else(|| self.home(user_id))
    }

    /// The scene the GM is viewing: the one they opened, the party's, or the first.
    fn gm_scene(&self, user_id: &str) -> Option<&SceneRow> {
        self.opened(user_id)
            .or_else(|| self.party())
            .or_else(|| self.live().next())
    }

    fn opened(&self, user_id: &str) -> Option<&SceneRow> {
        let place = self.places.get(user_id)?;
        self.find(place.viewing.as_deref())
    }

    fn current(&self, viewer: &User) -> Option<&SceneRow> {
        if is_gm(viewer) {
            self.gm_scene(&viewer.id)
        } else {
            self.player_scene(&viewer.id)
        }
    }

    /// The viewed scene, as `viewer` gets it. `gms` are the GMs connected to the game:
    /// players change nothing unless one of them is in the same scene.
    async fn snapshot(
        &self,
        pool: &SqlitePool,
        undo: &SceneUndoLog,
        viewer: &User,
        gms: &[String],
    ) -> Result<Option<SceneSnapshot>, sqlx::Error> {
        let Some(row) = self.current(viewer) else {
            return Ok(None);
        };
        let gm_here = gms.iter().any(|gm| {
            self.gm_scene(gm)
                .is_some_and(|theirs| theirs.scene.id == row.scene.id)
        });
        Ok(Some(SceneSnapshot {
            scene: row.scene.clone(),
            seq: row.seq,
            read_only: !is_gm(viewer) && !gm_here,
            images: scene_images::list(pool, &row.scene.id).await?,
            undo: scene_images::latest(undo, &viewer.id, &row.scene.id),
        }))
    }

    fn undo_info(&self, age: Duration, ttl: Duration, action: &Action) -> SceneUndo {
        let name = |id: &str| {
            self.rows
                .iter()
                .find(|row| row.scene.id == id)
                .map(|row| row.scene.name.clone())
        };
        let millis = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        let expires = matches!(action, Action::Deleted { .. }).then(|| SceneUndoExpiry {
            left_ms: millis(ttl.saturating_sub(age)),
            total_ms: millis(ttl),
        });
        let (action, scene_name) = match action {
            Action::Created { scene_id, copy } => (
                if *copy {
                    SceneUndoAction::Duplicated
                } else {
                    SceneUndoAction::Created
                },
                name(scene_id),
            ),
            Action::Renamed { scene_id, .. } => (SceneUndoAction::Renamed, name(scene_id)),
            Action::Published { scene_id, to } => (
                if *to {
                    SceneUndoAction::Published
                } else {
                    SceneUndoAction::Unpublished
                },
                name(scene_id),
            ),
            Action::Reordered { .. } => (SceneUndoAction::Reordered, None),
            Action::Deleted { scene_id, .. } => (SceneUndoAction::Deleted, name(scene_id)),
        };
        SceneUndo {
            action,
            scene_name,
            expires,
        }
    }
}

fn is_gm(user: &User) -> bool {
    user.role == UserRole::Admin
}

/// What `viewer` may know about the game's scenes.
pub async fn list(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    campaign_id: &str,
    viewer: &User,
) -> Result<SceneList, sqlx::Error> {
    let board = Board::load(pool, campaign_id).await?;
    list_from(pool, undo, &board, campaign_id, viewer).await
}

async fn list_from(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    board: &Board,
    campaign_id: &str,
    viewer: &User,
) -> Result<SceneList, sqlx::Error> {
    let id = |row: Option<&SceneRow>| row.map(|row| row.scene.id.clone());
    let current_scene_id = id(board.current(viewer));
    if !is_gm(viewer) {
        let home = id(board.home(&viewer.id));
        return Ok(SceneList {
            scenes: board
                .live()
                .filter(|row| row.scene.public || Some(&row.scene.id) == home.as_ref())
                .map(|row| row.scene.clone())
                .collect(),
            current_scene_id,
            home_scene_id: home,
            gm: None,
        });
    }
    let players = accounts::players(pool, campaign_id)
        .await?
        .into_iter()
        .map(|player| ScenePlayer {
            scene_id: id(board.player_scene(&player.id)),
            user_id: player.id,
            display_name: player.display_name,
        })
        .collect();
    Ok(SceneList {
        scenes: board.live().map(|row| row.scene.clone()).collect(),
        current_scene_id,
        home_scene_id: id(board.party()),
        gm: Some(SceneGmInfo {
            players,
            undo: undo
                .list
                .latest_with_age(&viewer.id, campaign_id)
                .map(|(age, action)| board.undo_info(age, undo.scene_ttl, &action)),
        }),
    })
}

/// The list and the viewed scene together, for a connection.
pub async fn view(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    viewer: &User,
) -> Result<(SceneList, Option<SceneSnapshot>), sqlx::Error> {
    let board = Board::load(pool, campaign_id).await?;
    let scenes = list_from(pool, undo, &board, campaign_id, viewer).await?;
    let snapshot = board
        .snapshot(pool, undo, viewer, &hub.gms(campaign_id))
        .await?;
    Ok((scenes, snapshot))
}

/// The viewed scene of `viewer`, with whether they may change it.
pub async fn snapshot(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    viewer: &User,
) -> Result<Option<SceneSnapshot>, sqlx::Error> {
    let board = Board::load(pool, campaign_id).await?;
    board
        .snapshot(pool, undo, viewer, &hub.gms(campaign_id))
        .await
}

/// Whether a player may open a scene that shows this image.
pub async fn show_asset(
    pool: &SqlitePool,
    campaign_id: &str,
    asset_id: &str,
    player: &User,
) -> Result<bool, sqlx::Error> {
    let scene_ids: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT scene_id FROM scene_images WHERE asset_id = ?")
            .bind(asset_id)
            .fetch_all(pool)
            .await?;
    if scene_ids.is_empty() {
        return Ok(false);
    }
    let board = Board::load(pool, campaign_id).await?;
    let home = board.home(&player.id).map(|row| &row.scene.id);
    Ok(scene_ids.iter().any(|id| {
        board
            .find(Some(id))
            .is_some_and(|row| row.scene.public || home == Some(id))
    }))
}

/// Numbers the scenes in this order.
async fn write_order(conn: &mut SqliteConnection, ids: &[String]) -> Result<(), sqlx::Error> {
    for (position, id) in (0_i64..).zip(ids) {
        sqlx::query("UPDATE scenes SET position = ? WHERE id = ?")
            .bind(position)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn insert(
    conn: &mut SqliteConnection,
    campaign_id: &str,
    name: &str,
    grid: SceneGrid,
) -> Result<Scene, sqlx::Error> {
    let scene = Scene {
        id: uuid::Uuid::now_v7().to_string(),
        campaign_id: campaign_id.to_owned(),
        name: name.to_owned(),
        public: false,
        grid,
    };
    sqlx::query(
        "INSERT INTO scenes (id, campaign_id, name, grid_color, grid_opacity, position, created_at,
                             updated_at)
         VALUES (?, ?, ?, ?, ?, 0, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&scene.id)
    .bind(campaign_id)
    .bind(name)
    .bind(&scene.grid.color)
    .bind(scene.grid.opacity)
    .execute(conn)
    .await?;
    Ok(scene)
}

/// GM only, like every change below (the caller checks). New scenes go last, private, and
/// nobody is moved to them.
pub async fn create(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    gm: &User,
    request: CreateSceneRequest,
) -> Result<Scene, SceneError> {
    let name = valid_name(&request.name)?;
    let mut order = Board::load(pool, campaign_id).await?.order();
    let mut tx = pool.begin().await?;
    let scene = insert(&mut tx, campaign_id, &name, SceneGrid::default()).await?;
    order.push(scene.id.clone());
    write_order(&mut tx, &order).await?;
    tx.commit().await?;
    undo.list.push(
        &gm.id,
        campaign_id,
        Action::Created {
            scene_id: scene.id.clone(),
            copy: false,
        },
    );
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    Ok(scene)
}

/// A private copy, with its images, right after the original.
pub async fn duplicate(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    scene_id: &str,
    gm: &User,
) -> Result<Scene, SceneError> {
    let board = Board::load(pool, campaign_id).await?;
    let original = board.require(scene_id)?;
    let taken = board.live().map(|row| row.scene.name.as_str()).collect();
    let name = copy_name(&original.scene.name, &taken);
    let mut tx = pool.begin().await?;
    let copy = insert(&mut tx, campaign_id, &name, original.scene.grid.clone()).await?;
    scene_images::copy(&mut tx, scene_id, &copy.id).await?;
    let mut order = board.order();
    let after = order
        .iter()
        .position(|id| id == scene_id)
        .map_or(order.len(), |index| index + 1);
    order.insert(after, copy.id.clone());
    write_order(&mut tx, &order).await?;
    tx.commit().await?;
    undo.list.push(
        &gm.id,
        campaign_id,
        Action::Created {
            scene_id: copy.id.clone(),
            copy: true,
        },
    );
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    Ok(copy)
}

/// Writes a scene's name, grid and visibility, and tells whoever is viewing it. Players browsing a
/// scene that stops being public go back to where the GM put them.
async fn write_scene(pool: &SqlitePool, hub: &Hub, scene: &Scene) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let seq: i64 = sqlx::query_scalar(
        "UPDATE scenes SET name = ?, public = ?, grid_color = ?, grid_opacity = ?, seq = seq + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ? RETURNING seq",
    )
    .bind(&scene.name)
    .bind(i64::from(scene.public))
    .bind(&scene.grid.color)
    .bind(scene.grid.opacity)
    .bind(&scene.id)
    .fetch_one(&mut *tx)
    .await?;
    if !scene.public {
        sqlx::query(
            "UPDATE scene_places SET viewing_scene_id = NULL WHERE viewing_scene_id = ?
             AND user_id IN (SELECT id FROM users WHERE role = 'player')",
        )
        .bind(&scene.id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    hub.publish(
        &scene.campaign_id,
        LiveEvent::SceneEvent {
            scene_id: scene.id.clone(),
            seq,
            event: SceneEvent::SceneChanged {
                scene: scene.clone(),
            },
        },
    );
    hub.publish(&scene.campaign_id, LiveEvent::ScenesChanged);
    Ok(())
}

pub async fn update(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    scene_id: &str,
    gm: &User,
    request: UpdateSceneRequest,
) -> Result<Scene, SceneError> {
    let name = request.name.as_deref().map(valid_name).transpose()?;
    let grid = request.grid.map(valid_grid).transpose()?;
    let _writing = hub.scene_writes.lock().await;
    let board = Board::load(pool, campaign_id).await?;
    let before = &board.require(scene_id)?.scene;
    let after = Scene {
        name: name.unwrap_or_else(|| before.name.clone()),
        public: request.public.unwrap_or(before.public),
        grid: grid.unwrap_or_else(|| before.grid.clone()),
        ..before.clone()
    };
    if after == *before {
        return Ok(after);
    }
    if after.name != before.name {
        undo.list.push(
            &gm.id,
            campaign_id,
            Action::Renamed {
                scene_id: scene_id.to_owned(),
                from: before.name.clone(),
                to: after.name.clone(),
            },
        );
    }
    if after.public != before.public {
        undo.list.push(
            &gm.id,
            campaign_id,
            Action::Published {
                scene_id: scene_id.to_owned(),
                to: after.public,
            },
        );
    }
    write_scene(pool, hub, &after).await?;
    if after.grid != before.grid {
        undo.edits.push(
            &gm.id,
            scene_id,
            Edit::Grid {
                before: before.grid.clone(),
                after: after.grid.clone(),
            },
        );
        Editor {
            pool,
            undo,
            hub,
            campaign_id,
            scene_id,
            gm,
        }
        .publish_undo();
    }
    Ok(after)
}

pub async fn reorder(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    gm: &User,
    request: OrderScenesRequest,
) -> Result<(), SceneError> {
    let from = Board::load(pool, campaign_id).await?.order();
    let to = request.scene_ids;
    let mut sorted = (from.clone(), to.clone());
    sorted.0.sort();
    sorted.1.sort();
    if sorted.0 != sorted.1 {
        return Err(SceneError::OrderInvalid);
    }
    if from == to {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    write_order(&mut tx, &to).await?;
    tx.commit().await?;
    undo.list
        .push(&gm.id, campaign_id, Action::Reordered { from, to });
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    Ok(())
}

/// Returns when it was deleted, if it was.
async fn set_deleted(
    conn: &mut SqliteConnection,
    scene_id: &str,
    deleted: bool,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE scenes SET deleted_at =
                CASE WHEN ? THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END
         WHERE id = ? RETURNING deleted_at",
    )
    .bind(deleted)
    .bind(scene_id)
    .fetch_one(conn)
    .await
}

/// Hides a scene everywhere. Its rows stay for [`SceneUndoLog::scene_ttl`], so undo brings
/// back everything in it, and whoever was there. Then it is erased.
pub async fn delete(
    pool: &SqlitePool,
    undo: &Arc<SceneUndoLog>,
    hub: &Arc<Hub>,
    campaign_id: &str,
    scene_id: &str,
    gm: &User,
) -> Result<Scene, SceneError> {
    let board = Board::load(pool, campaign_id).await?;
    let scene = board.require(scene_id)?.scene.clone();
    let deleted_at = set_deleted(&mut *pool.acquire().await?, scene_id, true).await?;
    undo.list.push(
        &gm.id,
        campaign_id,
        Action::Deleted {
            scene_id: scene_id.to_owned(),
            order: board.order(),
        },
    );
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    let (pool, undo, hub) = (pool.clone(), Arc::clone(undo), Arc::clone(hub));
    let (campaign_id, scene_id) = (campaign_id.to_owned(), scene_id.to_owned());
    tokio::spawn(async move {
        tokio::time::sleep(undo.scene_ttl).await;
        let erased = erase(&pool, &undo, &hub, &campaign_id, &scene_id, deleted_at).await;
        if let Err(error) = erased {
            // The next start does it (`purge_deleted`).
            tracing::error!("could not erase the deleted scene {scene_id}: {error}");
        }
    });
    Ok(scene)
}

/// Erases a deleted scene from the database and the undo histories, unless it was brought back
/// since (and maybe deleted again: then `deleted_at` is another).
async fn erase(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    scene_id: &str,
    deleted_at: Option<String>,
) -> Result<(), sqlx::Error> {
    let _writing = hub.scene_writes.lock().await;
    let erased = sqlx::query("DELETE FROM scenes WHERE id = ? AND deleted_at = ?")
        .bind(scene_id)
        .bind(deleted_at)
        .execute(pool)
        .await?
        .rows_affected();
    if erased > 0 {
        undo.forget_scene(scene_id);
        hub.publish(campaign_id, LiveEvent::ScenesChanged);
    }
    Ok(())
}

/// Undoes the GM's latest change to the scenes. One that can't be undone any more is dropped
/// from the history, so the one before it is next.
pub async fn undo(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    gm: &User,
) -> Result<(), SceneError> {
    let action = undo
        .list
        .pop(&gm.id, campaign_id)
        .ok_or(SceneError::UndoEmpty)?;
    let _writing = hub.scene_writes.lock().await;
    let result = revert(pool, undo, hub, campaign_id, &action).await;
    if matches!(result, Err(SceneError::Database(_))) {
        undo.list.push(&gm.id, campaign_id, action);
    }
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    result
}

/// Puts the grid back as it was. The caller holds `scene_writes`.
pub async fn revert_grid(
    editor: &Editor<'_>,
    before: &SceneGrid,
    after: &SceneGrid,
) -> Result<(), SceneError> {
    let board = Board::load(editor.pool, editor.campaign_id).await?;
    let mut scene = board.require(editor.scene_id)?.scene.clone();
    if scene.grid != *after {
        return Err(SceneError::UndoConflict);
    }
    scene.grid = before.clone();
    Ok(write_scene(editor.pool, editor.hub, &scene).await?)
}

async fn revert(
    pool: &SqlitePool,
    undo: &SceneUndoLog,
    hub: &Hub,
    campaign_id: &str,
    action: &Action,
) -> Result<(), SceneError> {
    let board = Board::load(pool, campaign_id).await?;
    let scene = |id: &str| {
        board
            .find(Some(id))
            .map(|row| row.scene.clone())
            .ok_or(SceneError::UndoConflict)
    };
    match action {
        Action::Created { scene_id, .. } => {
            scene(scene_id)?;
            // A copy that nobody touched goes away with the images it was made with.
            if undo.edits.any(scene_id) && !scene_images::list(pool, scene_id).await?.is_empty() {
                return Err(SceneError::UndoSceneInUse);
            }
            // There is no redo: nothing to keep it for.
            sqlx::query("DELETE FROM scenes WHERE id = ?")
                .bind(scene_id)
                .execute(pool)
                .await?;
            undo.forget_scene(scene_id);
        }
        Action::Renamed { scene_id, from, to } => {
            let mut scene = scene(scene_id)?;
            if scene.name != *to {
                return Err(SceneError::UndoConflict);
            }
            scene.name.clone_from(from);
            write_scene(pool, hub, &scene).await?;
        }
        Action::Published { scene_id, to } => {
            let mut scene = scene(scene_id)?;
            if scene.public != *to {
                return Err(SceneError::UndoConflict);
            }
            scene.public = !to;
            write_scene(pool, hub, &scene).await?;
        }
        Action::Reordered { from, to } => {
            if board.order() != *to {
                return Err(SceneError::UndoConflict);
            }
            let mut tx = pool.begin().await?;
            write_order(&mut tx, from).await?;
            tx.commit().await?;
        }
        Action::Deleted { scene_id, order } => {
            if !board
                .rows
                .iter()
                .any(|row| row.deleted && row.scene.id == *scene_id)
            {
                return Err(SceneError::UndoConflict);
            }
            // As it was, with any scene that appeared since at the end.
            let mut order = order.clone();
            let mut newer = board.order();
            newer.retain(|id| !order.contains(id));
            order.append(&mut newer);
            let mut tx = pool.begin().await?;
            set_deleted(&mut tx, scene_id, false).await?;
            write_order(&mut tx, &order).await?;
            tx.commit().await?;
        }
    }
    Ok(())
}

/// Moves players to a scene: the ones listed, or the whole party with the GM.
pub async fn move_players(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    scene_id: &str,
    request: MoveToSceneRequest,
) -> Result<Scene, SceneError> {
    let board = Board::load(pool, campaign_id).await?;
    let scene = board.require(scene_id)?.scene.clone();
    match request.user_ids {
        None => {
            let mut tx = pool.begin().await?;
            sqlx::query("UPDATE campaigns SET party_scene_id = ? WHERE id = ?")
                .bind(scene_id)
                .bind(campaign_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM scene_places WHERE campaign_id = ?")
                .bind(campaign_id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }
        Some(user_ids) => {
            let players: HashSet<String> = accounts::players(pool, campaign_id)
                .await?
                .into_iter()
                .map(|player| player.id)
                .collect();
            if user_ids.is_empty() || !user_ids.iter().all(|id| players.contains(id)) {
                return Err(SceneError::TargetsInvalid);
            }
            let mut tx = pool.begin().await?;
            for user_id in &user_ids {
                sqlx::query(
                    "INSERT INTO scene_places (campaign_id, user_id, placed_scene_id)
                     VALUES (?, ?, ?)
                     ON CONFLICT (campaign_id, user_id) DO UPDATE
                     SET placed_scene_id = excluded.placed_scene_id, viewing_scene_id = NULL",
                )
                .bind(campaign_id)
                .bind(user_id)
                .bind(scene_id)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
        }
    }
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    Ok(scene)
}

/// Opens a scene for `viewer` only.
pub async fn open(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    scene_id: &str,
    viewer: &User,
) -> Result<(), SceneError> {
    let board = Board::load(pool, campaign_id).await?;
    let row = board.require(scene_id)?;
    let home = !is_gm(viewer)
        && board
            .home(&viewer.id)
            .is_some_and(|home| home.scene.id == scene_id);
    if !is_gm(viewer) && !row.scene.public && !home {
        return Err(SceneError::NotFound);
    }
    sqlx::query(
        "INSERT INTO scene_places (campaign_id, user_id, viewing_scene_id) VALUES (?, ?, ?)
         ON CONFLICT (campaign_id, user_id) DO UPDATE
         SET viewing_scene_id = excluded.viewing_scene_id",
    )
    .bind(campaign_id)
    .bind(&viewer.id)
    // At home a player isn't browsing: they follow the party again.
    .bind((!home).then_some(scene_id))
    .execute(pool)
    .await?;
    hub.publish(campaign_id, LiveEvent::ScenesChanged);
    Ok(())
}

/// Removes deleted scenes for good. Run at startup, for those the server stopped before erasing.
pub async fn purge_deleted(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM scenes WHERE deleted_at IS NOT NULL")
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_get_the_next_free_number() {
        let taken = HashSet::from(["Vila", "Vila (2)"]);
        assert_eq!(copy_name("Vila", &taken), "Vila (3)");
        assert_eq!(copy_name("Vila (2)", &taken), "Vila (3)");
        assert_eq!(copy_name("Torre (norte)", &taken), "Torre (norte) (2)");
        let long = "á".repeat(SCENE_NAME_MAX);
        assert_eq!(copy_name(&long, &taken).chars().count(), SCENE_NAME_MAX);
    }
}
