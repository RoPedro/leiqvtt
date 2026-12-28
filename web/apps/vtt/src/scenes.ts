// The open game's scenes (docs/TODO.md §3.4): the list for the Scenes panel and the scene
// being viewed. The server decides what each user sees and pushes it over the live
// connection, so nothing here changes until the server says so.

import {
  ApiRequestError,
  type PlaceImageRequest,
  type Scene,
  type SceneEvent,
  type SceneImage,
  type SceneImageChange,
  type SceneList,
  type SceneSnapshot,
  type ServerFrame,
} from "@leiqvtt/client-sdk";
import { createSignal, onSettled } from "solid-js";
import { api } from "./api";
import { subscribeGame } from "./live";
import { m } from "./paraglide/messages.js";

const EMPTY: SceneList = { scenes: [], current_scene_id: null, home_scene_id: null, gm: null };

const [list, setList] = createSignal<SceneList>(EMPTY);
const [viewed, setViewed] = createSignal<SceneSnapshot | null>(null);
/** Whether the list has arrived: before that, "no scenes" would be a guess. */
const [ready, setReady] = createSignal(false);

export { list as sceneList, ready as scenesReady, viewed as viewedScene };

export function findScene(id: string | null): Scene | undefined {
  return list().scenes.find((scene) => scene.id === id);
}

function sceneFrame(frame: ServerFrame): void {
  switch (frame.type) {
    case "welcome":
      setList(frame.data.scenes);
      setViewed(frame.data.scene);
      setReady(true);
      break;
    case "scenes_changed":
      setList(frame.data.scenes);
      break;
    case "scene_opened":
      setViewed(frame.data.snapshot);
      break;
    case "scene_event": {
      const { scene_id, seq, event } = frame.data;
      setViewed((now) => {
        if (now?.scene.id !== scene_id || seq <= now.seq) return now;
        return { ...changed(now, event), seq };
      });
      break;
    }
    case "scene_access": {
      const { scene_id, read_only } = frame.data;
      setViewed((now) => (now?.scene.id === scene_id ? { ...now, read_only } : now));
      break;
    }
    case "scene_undo": {
      const { scene_id, undo } = frame.data;
      setViewed((now) => (now?.scene.id === scene_id ? { ...now, undo } : now));
      break;
    }
    default:
      break;
  }
}

/** Images this user is moving: how many answers are still due. */
const moving = new Map<string, number>();

function withImage(now: SceneSnapshot, image: SceneImage): SceneSnapshot {
  const known = now.images.some((each) => each.id === image.id);
  return {
    ...now,
    images: known
      ? now.images.map((each) => (each.id === image.id ? image : each))
      : [...now.images, image],
  };
}

function changed(now: SceneSnapshot, event: SceneEvent): SceneSnapshot {
  switch (event.type) {
    case "scene_changed":
      return { ...now, scene: event.data.scene };
    case "images_changed":
      return event.data.images.reduce((scene, image) => {
        // While being moved here it stays where the user left it: this is an older place.
        const mine = moving.has(image.id)
          ? scene.images.find((each) => each.id === image.id)
          : undefined;
        return withImage(scene, mine ? { ...image, rect: mine.rect } : image);
      }, now);
    case "images_removed": {
      const { image_ids } = event.data;
      return { ...now, images: now.images.filter((each) => !image_ids.includes(each.id)) };
    }
    default:
      // An event this version doesn't know still counts as seen.
      return now;
  }
}

// ── Changing the viewed scene (the GM's) ──

const [problem, setProblem] = createSignal<string | undefined>();

/** Why the last change to the map didn't work. */
export { problem as sceneProblem, setProblem as setSceneProblem };

/** Runs a change to the map; what goes wrong is shown over it. */
export async function editScene(action: () => Promise<unknown>): Promise<void> {
  setProblem(undefined);
  try {
    await action();
  } catch (e) {
    setProblem(sceneErrorText(e));
  }
}

function currentSceneId(): string {
  const id = viewed()?.scene.id;
  if (id === undefined) throw new ApiRequestError(404, "scene_not_found", "no scene is open");
  return id;
}

export async function placeImage(
  gameId: string,
  sceneId: string,
  request: PlaceImageRequest,
): Promise<void> {
  await api.placeSceneImage(gameId, sceneId, request);
}

/** Changes images together: all or none, and one step to undo. */
export async function updateImages(gameId: string, changes: SceneImageChange[]): Promise<void> {
  const sceneId = currentSceneId();
  const rects = (images: readonly { id: string; rect?: SceneImage["rect"] | undefined }[]) =>
    new Map(images.flatMap(({ id, rect }) => (rect ? [[id, rect] as const] : [])));
  const put = (at: ReadonlyMap<string, SceneImage["rect"]>) =>
    setViewed(
      (now) =>
        now && {
          ...now,
          images: now.images.map((image) => ({ ...image, rect: at.get(image.id) ?? image.rect })),
        },
    );
  // Shown there at once: the answer takes a moment.
  const moves = rects(changes.map(({ image_id, rect }) => ({ id: image_id, rect })));
  let result = rects((viewed()?.images ?? []).filter((image) => moves.has(image.id)));
  for (const id of moves.keys()) moving.set(id, (moving.get(id) ?? 0) + 1);
  if (moves.size > 0) put(moves);
  try {
    result = rects((await api.updateSceneImages(gameId, sceneId, { changes })).images);
  } finally {
    const settled = new Map<string, SceneImage["rect"]>();
    for (const id of moves.keys()) {
      const left = (moving.get(id) ?? 1) - 1;
      if (left > 0) moving.set(id, left);
      else {
        moving.delete(id);
        const rect = result.get(id);
        if (rect) settled.set(id, rect);
      }
    }
    if (settled.size > 0) put(settled);
  }
}

export async function deleteImages(gameId: string, imageIds: string[]): Promise<void> {
  await api.deleteSceneImages(gameId, currentSceneId(), { image_ids: imageIds });
}

export async function undoEdit(gameId: string): Promise<void> {
  await api.undoSceneEdit(gameId, currentSceneId());
}

/** Keeps the scenes of `gameId` while the calling component (the game screen) lives. */
export function useGameScenes(gameId: string): void {
  onSettled(() => {
    setList(EMPTY);
    setViewed(null);
    setReady(false);
    setProblem(undefined);
    return subscribeGame(gameId, sceneFrame);
  });
}

export function sceneErrorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "scene_not_found":
      return m.scene_error_not_found();
    case "scene_name_required":
      return m.scene_error_name_required();
    case "scene_name_too_long":
      return m.scene_error_name_too_long();
    case "scene_order_invalid":
      return m.scene_error_order();
    case "scene_targets_invalid":
      return m.document_error_assignee();
    case "undo_empty":
      return m.undo_error_empty();
    case "undo_conflict":
      return m.undo_error_conflict();
    case "undo_scene_in_use":
      return m.undo_error_scene_in_use();
    case "scene_image_not_found":
    case "asset_not_found":
      return m.map_error_image_gone();
    case "scene_image_locked":
      return m.map_error_locked();
    case "scene_rect_invalid":
      return m.map_error_rect();
    case "scene_full":
      return m.map_error_full();
    case "document_image_missing":
      return m.map_error_document_image();
    default:
      return m.games_error_generic({ code: error.code });
  }
}
