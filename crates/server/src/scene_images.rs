//! The images on a scene (docs/TODO.md §3.1, §3.3 and §9; protocol `scene` module): map
//! images, and the images of documents dropped on the map. Changing them is the GM's (the
//! caller checks). What was changed here, and the scene's grid, share one undo history per
//! person and scene.

use leiqvtt_geometry::Rect;
use leiqvtt_geometry::placement::{self, SIDE_MAX, SIDE_MIN, Snap};
use leiqvtt_protocol::{
    DeleteSceneImagesRequest, ImageOrder, ImageSource, PlaceImageRequest, SCENE_IMAGES_MAX,
    SceneEdit, SceneEvent, SceneGrid, SceneImage, SceneLayer, SceneRect, UpdateSceneImagesRequest,
    User,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row as _, SqliteConnection, SqlitePool};

use crate::live::{Hub, LiveEvent};
use crate::scenes::{self, SceneError, SceneUndoLog};
use crate::{assets, documents};

/// How far from the origin an image may be, in cells.
const DISTANCE_MAX: f64 = 10_000.0;

/// An image with what clients aren't told.
#[derive(Debug, Clone)]
pub struct Placed {
    image: SceneImage,
    /// Kept for turning the image into this document's token.
    document_id: Option<String>,
}

/// One image, before and after a change. Missing before: it was placed. Missing after: it was
/// deleted.
#[derive(Debug, Clone)]
pub struct Change {
    before: Option<Placed>,
    after: Option<Placed>,
}

impl Change {
    fn kind(&self) -> SceneEdit {
        let (Some(before), Some(after)) = (&self.before, &self.after) else {
            return if self.before.is_none() {
                SceneEdit::ImagePlaced
            } else {
                SceneEdit::ImageDeleted
            };
        };
        let (before, after) = (&before.image, &after.image);
        if before.rect != after.rect {
            SceneEdit::ImageMoved
        } else if before.z != after.z {
            SceneEdit::ImageReordered
        } else if after.locked {
            SceneEdit::ImageLocked
        } else {
            SceneEdit::ImageUnlocked
        }
    }

    fn reversed(&self) -> Self {
        Self {
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// What one request changed inside a scene, with what undoing it needs.
#[derive(Debug, Clone)]
pub enum Edit {
    /// At least one, all of the same kind: all placed, all deleted or all changed.
    Images(Vec<Change>),
    Grid {
        before: SceneGrid,
        after: SceneGrid,
    },
}

impl Edit {
    fn kind(&self) -> SceneEdit {
        match self {
            Edit::Images(changes) => changes.first().map_or(SceneEdit::ImageMoved, Change::kind),
            Edit::Grid { .. } => SceneEdit::GridChanged,
        }
    }
}

/// A scene, and who is changing it.
#[derive(Clone, Copy)]
pub struct Editor<'a> {
    pub pool: &'a SqlitePool,
    pub undo: &'a SceneUndoLog,
    pub hub: &'a Hub,
    pub campaign_id: &'a str,
    pub scene_id: &'a str,
    pub gm: &'a User,
}

const COLUMNS: &str = "id, asset_id, document_id, layer, z, x, y, width, height, locked";

fn layer_name(layer: SceneLayer) -> &'static str {
    match layer {
        SceneLayer::Map => "map",
        SceneLayer::Tokens => "tokens",
    }
}

fn from_row(row: &SqliteRow) -> Result<Placed, sqlx::Error> {
    Ok(Placed {
        image: SceneImage {
            id: row.try_get("id")?,
            asset_id: row.try_get("asset_id")?,
            layer: if row.try_get::<&str, _>("layer")? == "map" {
                SceneLayer::Map
            } else {
                SceneLayer::Tokens
            },
            z: row.try_get("z")?,
            rect: SceneRect {
                x: row.try_get("x")?,
                y: row.try_get("y")?,
                width: row.try_get("width")?,
                height: row.try_get("height")?,
            },
            locked: row.try_get::<i64, _>("locked")? != 0,
        },
        document_id: row.try_get("document_id")?,
    })
}

async fn load(pool: &SqlitePool, scene_id: &str) -> Result<Vec<Placed>, sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM scene_images WHERE scene_id = ? ORDER BY layer, z, id"
    )))
    .bind(scene_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(from_row)
    .collect()
}

/// The images of a scene, from bottom to top.
pub async fn list(pool: &SqlitePool, scene_id: &str) -> Result<Vec<SceneImage>, sqlx::Error> {
    let placed = load(pool, scene_id).await?;
    Ok(placed.into_iter().map(|placed| placed.image).collect())
}

fn find<'a>(images: &'a [Placed], id: &str) -> Option<&'a Placed> {
    images.iter().find(|placed| placed.image.id == id)
}

/// The z above (or below) everything else in a layer.
fn end_of(images: &[Placed], layer: SceneLayer, order: ImageOrder, except: &str) -> i64 {
    let others = images
        .iter()
        .map(|placed| &placed.image)
        .filter(|image| image.layer == layer && image.id != except)
        .map(|image| image.z);
    match order {
        ImageOrder::Front => others.max().map_or(0, |z| z + 1),
        ImageOrder::Back => others.min().map_or(0, |z| z - 1),
    }
}

async fn insert(
    conn: &mut SqliteConnection,
    scene_id: &str,
    placed: &Placed,
) -> Result<(), sqlx::Error> {
    let image = &placed.image;
    sqlx::query(
        "INSERT INTO scene_images (id, scene_id, asset_id, document_id, layer, z, x, y, width,
                                   height, locked)
         VALUES (?, ?, ?, (SELECT id FROM documents WHERE id = ?), ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&image.id)
    .bind(scene_id)
    .bind(&image.asset_id)
    // Undoing a deletion: the document may be gone by now.
    .bind(&placed.document_id)
    .bind(layer_name(image.layer))
    .bind(image.z)
    .bind(image.rect.x)
    .bind(image.rect.y)
    .bind(image.rect.width)
    .bind(image.rect.height)
    .bind(image.locked)
    .execute(conn)
    .await?;
    Ok(())
}

/// Writes every change or none, and returns the scene's new number.
async fn write(pool: &SqlitePool, scene_id: &str, changes: &[Change]) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    for change in changes {
        match (&change.before, &change.after) {
            (None, Some(after)) => insert(&mut tx, scene_id, after).await?,
            (Some(_), Some(after)) => {
                let image = &after.image;
                sqlx::query(
                    "UPDATE scene_images
                     SET z = ?, x = ?, y = ?, width = ?, height = ?, locked = ?
                     WHERE id = ?",
                )
                .bind(image.z)
                .bind(image.rect.x)
                .bind(image.rect.y)
                .bind(image.rect.width)
                .bind(image.rect.height)
                .bind(image.locked)
                .bind(&image.id)
                .execute(&mut *tx)
                .await?;
            }
            (Some(before), None) => {
                sqlx::query("DELETE FROM scene_images WHERE id = ?")
                    .bind(&before.image.id)
                    .execute(&mut *tx)
                    .await?;
            }
            (None, None) => {}
        }
    }
    let seq = sqlx::query_scalar("UPDATE scenes SET seq = seq + 1 WHERE id = ? RETURNING seq")
        .bind(scene_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(seq)
}

/// Copies every image of a scene to a new one.
pub async fn copy(
    conn: &mut SqliteConnection,
    from_scene: &str,
    to_scene: &str,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM scene_images WHERE scene_id = ? ORDER BY id"
    )))
    .bind(from_scene)
    .fetch_all(&mut *conn)
    .await?;
    for row in &rows {
        let mut placed = from_row(row)?;
        placed.image.id = uuid::Uuid::now_v7().to_string();
        insert(conn, to_scene, &placed).await?;
    }
    Ok(())
}

/// What `user_id` would undo in a scene.
pub fn latest(undo: &SceneUndoLog, user_id: &str, scene_id: &str) -> Option<SceneEdit> {
    undo.edits.latest(user_id, scene_id).map(|edit| edit.kind())
}

fn valid(rect: &SceneRect) -> Result<(), SceneError> {
    let side = |side: f64| (SIDE_MIN - 1e-6..=SIDE_MAX).contains(&side);
    let near = |at: f64| at.abs() <= DISTANCE_MAX;
    if side(rect.width) && side(rect.height) && near(rect.x) && near(rect.y) {
        Ok(())
    } else {
        Err(SceneError::RectInvalid)
    }
}

/// Without rounding noise like 0.5000000000000004.
fn tidy(rect: SceneRect) -> SceneRect {
    let tidy = |value: f64| (value * 1e6).round() / 1e6;
    SceneRect {
        x: tidy(rect.x),
        y: tidy(rect.y),
        width: tidy(rect.width),
        height: tidy(rect.height),
    }
}

fn from_geometry(rect: Rect) -> SceneRect {
    tidy(SceneRect {
        x: rect.min_x,
        y: rect.min_y,
        width: rect.width(),
        height: rect.height(),
    })
}

impl Editor<'_> {
    async fn require_scene(&self) -> Result<(), SceneError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM scenes
                            WHERE id = ? AND campaign_id = ? AND deleted_at IS NULL)",
        )
        .bind(self.scene_id)
        .bind(self.campaign_id)
        .fetch_one(self.pool)
        .await?;
        if exists {
            Ok(())
        } else {
            Err(SceneError::NotFound)
        }
    }

    /// Tells the author what they can undo now.
    pub fn publish_undo(&self) {
        self.hub.publish(
            self.campaign_id,
            LiveEvent::SceneUndoChanged {
                scene_id: self.scene_id.to_owned(),
                user_id: self.gm.id.clone(),
            },
        );
    }

    /// Writes changes of one kind and tells whoever is viewing the scene.
    async fn apply(&self, changes: &[Change]) -> Result<(), sqlx::Error> {
        let images: Vec<SceneImage> = changes
            .iter()
            .filter_map(|change| change.after.as_ref())
            .map(|placed| placed.image.clone())
            .collect();
        let event = if images.is_empty() {
            SceneEvent::ImagesRemoved {
                image_ids: changes
                    .iter()
                    .filter_map(|change| change.before.as_ref())
                    .map(|placed| placed.image.id.clone())
                    .collect(),
            }
        } else {
            SceneEvent::ImagesChanged { images }
        };
        let seq = write(self.pool, self.scene_id, changes).await?;
        self.hub.publish(
            self.campaign_id,
            LiveEvent::SceneEvent {
                scene_id: self.scene_id.to_owned(),
                seq,
                event,
            },
        );
        Ok(())
    }

    /// Applies changes and remembers them as one step for undo.
    async fn change(&self, changes: Vec<Change>) -> Result<(), SceneError> {
        if changes.is_empty() {
            return Ok(());
        }
        self.apply(&changes).await?;
        self.undo
            .edits
            .push(&self.gm.id, self.scene_id, Edit::Images(changes));
        self.publish_undo();
        Ok(())
    }

    pub async fn place(
        &self,
        assets_dir: &std::path::Path,
        request: PlaceImageRequest,
    ) -> Result<SceneImage, SceneError> {
        let _writing = self.hub.scene_writes.lock().await;
        self.require_scene().await?;
        let images = load(self.pool, self.scene_id).await?;
        if images.len() >= SCENE_IMAGES_MAX {
            return Err(SceneError::Full);
        }
        let (asset_id, document_id, layer) = match request.source {
            ImageSource::Asset { asset_id } => (asset_id, None, SceneLayer::Map),
            ImageSource::Document { document_id } => {
                let document =
                    documents::get(self.pool, self.campaign_id, &document_id, self.gm).await?;
                let asset_id = document
                    .summary
                    .image_asset_id
                    .ok_or(SceneError::DocumentImageMissing)?;
                (asset_id, Some(document_id), SceneLayer::Tokens)
            }
        };
        let asset = assets::get(self.pool, &asset_id).await?.asset;
        if asset.campaign_id != self.campaign_id {
            return Err(assets::AssetError::NotFound.into());
        }
        let pixels = assets::pixels(self.pool, assets_dir, &asset).await?;
        let snap = |snap| if request.free { Snap::Free } else { snap };
        let rect = from_geometry(match layer {
            SceneLayer::Map => {
                placement::map_image(request.x, request.y, pixels, snap(Snap::Junctions))
            }
            SceneLayer::Tokens => placement::token(request.x, request.y, pixels, snap(Snap::Cells)),
        });
        valid(&rect)?;
        let image = SceneImage {
            id: uuid::Uuid::now_v7().to_string(),
            asset_id,
            layer,
            z: end_of(&images, layer, ImageOrder::Front, ""),
            rect,
            locked: false,
        };
        let placed = Placed {
            image: image.clone(),
            document_id,
        };
        self.change(vec![Change {
            before: None,
            after: Some(placed),
        }])
        .await?;
        Ok(image)
    }

    /// Changes images, all or none, and returns the ones asked about.
    pub async fn update(
        &self,
        request: UpdateSceneImagesRequest,
    ) -> Result<Vec<SceneImage>, SceneError> {
        let _writing = self.hub.scene_writes.lock().await;
        self.require_scene().await?;
        let before = load(self.pool, self.scene_id).await?;
        let mut after = before.clone();
        for change in &request.changes {
            let index = after
                .iter()
                .position(|placed| placed.image.id == change.image_id)
                .ok_or(SceneError::ImageNotFound)?;
            let mut image = after[index].image.clone();
            let was_locked = image.locked;
            image.locked = change.locked.unwrap_or(was_locked);
            if was_locked && image.locked && (change.rect.is_some() || change.order.is_some()) {
                return Err(SceneError::ImageLocked);
            }
            if let Some(rect) = change.rect {
                valid(&rect)?;
                image.rect = tidy(rect);
            }
            if let Some(order) = change.order {
                let z = end_of(&after, image.layer, order, &image.id);
                image.z = match order {
                    ImageOrder::Front => image.z.max(z),
                    ImageOrder::Back => image.z.min(z),
                };
            }
            after[index].image = image;
        }
        let asked = after
            .iter()
            .map(|placed| &placed.image)
            .filter(|image| request.changes.iter().any(|c| c.image_id == image.id))
            .cloned()
            .collect();
        let changes = before
            .into_iter()
            .zip(after)
            .filter(|(before, after)| before.image != after.image)
            .map(|(before, after)| Change {
                before: Some(before),
                after: Some(after),
            })
            .collect();
        self.change(changes).await?;
        Ok(asked)
    }

    /// Deletes images, all or none.
    pub async fn delete(&self, request: DeleteSceneImagesRequest) -> Result<(), SceneError> {
        let _writing = self.hub.scene_writes.lock().await;
        self.require_scene().await?;
        let images = load(self.pool, self.scene_id).await?;
        if request
            .image_ids
            .iter()
            .any(|id| find(&images, id).is_none())
        {
            return Err(SceneError::ImageNotFound);
        }
        let changes: Vec<Change> = images
            .into_iter()
            .filter(|placed| request.image_ids.contains(&placed.image.id))
            .map(|placed| Change {
                before: Some(placed),
                after: None,
            })
            .collect();
        let locked = |change: &Change| change.before.as_ref().is_some_and(|b| b.image.locked);
        if changes.iter().any(locked) {
            return Err(SceneError::ImageLocked);
        }
        self.change(changes).await
    }

    /// Undoes the author's latest change inside the scene. One that can't be undone any more
    /// is dropped from the history, so the one before it is next.
    pub async fn undo(&self) -> Result<(), SceneError> {
        let _writing = self.hub.scene_writes.lock().await;
        self.require_scene().await?;
        let edit = self
            .undo
            .edits
            .pop(&self.gm.id, self.scene_id)
            .ok_or(SceneError::UndoEmpty)?;
        let result = self.revert(&edit).await;
        if matches!(result, Err(SceneError::Database(_))) {
            self.undo.edits.push(&self.gm.id, self.scene_id, edit);
        }
        self.publish_undo();
        result
    }

    async fn revert(&self, edit: &Edit) -> Result<(), SceneError> {
        let changes = match edit {
            Edit::Grid { before, after } => {
                return scenes::revert_grid(self, before, after).await;
            }
            Edit::Images(changes) => changes,
        };
        let images = load(self.pool, self.scene_id).await?;
        for change in changes {
            let Some(id) = change
                .before
                .as_ref()
                .or(change.after.as_ref())
                .map(|placed| &placed.image.id)
            else {
                continue;
            };
            let now = find(&images, id).map(|placed| &placed.image);
            if now != change.after.as_ref().map(|placed| &placed.image) {
                return Err(SceneError::UndoConflict);
            }
            // Bringing an image back needs its file: it may be gone from the library.
            if let (None, Some(before)) = (now, &change.before) {
                match assets::get(self.pool, &before.image.asset_id).await {
                    Err(assets::AssetError::NotFound) => return Err(SceneError::UndoConflict),
                    other => other?,
                };
            }
        }
        let reversed: Vec<Change> = changes.iter().map(Change::reversed).collect();
        Ok(self.apply(&reversed).await?)
    }
}
