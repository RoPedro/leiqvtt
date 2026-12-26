// The open game's scenes (docs/TODO.md §3.4): the list for the Scenes panel and the scene
// being viewed. The server decides what each user sees and pushes it over the live
// connection, so nothing here changes until the server says so.

import {
  ApiRequestError,
  type Scene,
  type SceneList,
  type SceneSnapshot,
  type ServerFrame,
} from "@leiqvtt/client-sdk";
import { createSignal, onSettled } from "solid-js";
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
        // An event this version doesn't know still counts as seen.
        return event.type === "scene_changed"
          ? { ...now, seq, scene: event.data.scene }
          : { ...now, seq };
      });
      break;
    }
    case "scene_access": {
      const { scene_id, read_only } = frame.data;
      setViewed((now) => (now?.scene.id === scene_id ? { ...now, read_only } : now));
      break;
    }
    default:
      break;
  }
}

/** Keeps the scenes of `gameId` while the calling component (the game screen) lives. */
export function useGameScenes(gameId: string): void {
  onSettled(() => {
    setList(EMPTY);
    setViewed(null);
    setReady(false);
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
    default:
      return m.games_error_generic({ code: error.code });
  }
}
