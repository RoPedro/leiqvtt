import type { SceneSnapshot } from "@leiqvtt/client-sdk";
import type { TabletopScene } from "@leiqvtt/tabletop";
import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";
import { m } from "../paraglide/messages.js";
import {
  deleteImages,
  editScene,
  findScene,
  sceneErrorText,
  sceneList,
  sceneProblem,
  scenesReady,
  undoEdit,
  updateImages,
  viewedScene,
} from "../scenes";
import type { Role } from "../session";
import { mountTabletop, tabletop, tabletopState } from "../tabletop";
import { selectedImages, unlocked } from "./ImageBar";
import { MapDrop } from "./MapDrop";
import { undoTarget } from "./undoKey";

function toTabletop(snapshot: SceneSnapshot | null): TabletopScene | null {
  if (!snapshot) return null;
  const { scene, images } = snapshot;
  return {
    id: scene.id,
    grid: scene.grid,
    images: images.map(({ asset_id, ...image }) => ({ ...image, assetId: asset_id })),
  };
}

/** The map: the renderer's canvas, or why there is nothing on it. */
export function SceneCanvas(props: { role: Role; gameId: string }) {
  let host!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  onSettled(() =>
    mountTabletop(
      host,
      canvas,
      (moves) =>
        void editScene(() =>
          updateImages(
            props.gameId,
            moves.map(({ id, rect: { x, y, width, height } }) => ({
              image_id: id,
              rect: { x, y, width, height },
            })),
          ),
        ),
    ),
  );
  createEffect(
    () => ({ table: tabletop(), scene: toTabletop(viewedScene()) }),
    ({ table, scene }) => table?.setScene(scene),
  );
  createEffect(
    () => ({ table: tabletop(), isGm: props.role === "gm" }),
    ({ table, isGm }) => table?.setEditable(isGm),
  );
  const onKeyDown = (event: KeyboardEvent) => {
    if (props.role !== "gm" || event.key !== "Delete") return;
    const images = unlocked(selectedImages());
    if (images.length === 0) return;
    event.preventDefault();
    void editScene(() =>
      deleteImages(
        props.gameId,
        images.map((image) => image.id),
      ),
    );
  };
  // Undo has no button, so its shortcut works wherever the focus is.
  onSettled(() => {
    const onUndoKey = (event: KeyboardEvent) => {
      if (undoTarget(event) !== "map") return;
      if (props.role !== "gm" || !viewedScene()?.undo) return;
      event.preventDefault();
      void editScene(() => undoEdit(props.gameId));
    };
    window.addEventListener("keydown", onUndoKey);
    return () => window.removeEventListener("keydown", onUndoKey);
  });
  const message = () => {
    if (tabletopState() === "failed") return m.canvas_failed();
    if (!scenesReady() || viewedScene()) return undefined;
    return props.role === "gm" ? m.scene_none_gm() : m.scene_none_player();
  };
  return (
    <div class="stage__canvas" ref={host}>
      <canvas
        ref={canvas}
        class="stage__map"
        tabindex="0"
        onKeyDown={onKeyDown}
        aria-label={viewedScene()?.scene.name ?? m.canvas_label()}
      />
      <Show when={message()}>
        <p class="stage__placeholder">{message()}</p>
      </Show>
      <MapDrop role={props.role} gameId={props.gameId} host={() => host} />
    </div>
  );
}

/**
 * Why a scene doesn't respond (docs/TODO.md §3.4: read-only while the GM isn't in it): the
 * player's side, and the GM's when their own preview is what pauses the party.
 */
export function SceneNotice(props: { role: Role; gameId: string }) {
  const [error, setError] = createSignal<string | undefined>();
  const party = () => {
    const home = findScene(sceneList().home_scene_id);
    return props.role === "gm" && home && home.id !== viewedScene()?.scene.id ? home : undefined;
  };
  const goTo = async (sceneId: string) => {
    setError(undefined);
    try {
      await api.viewScene(props.gameId, sceneId);
    } catch (e) {
      setError(sceneErrorText(e));
    }
  };
  return (
    <div class="stage__notices" role="status">
      <Show when={viewedScene()?.read_only}>
        <p class="stage__notice">{m.scene_read_only()}</p>
      </Show>
      <Show when={party()}>
        {(home) => (
          <p class="stage__notice">
            {m.scene_party_paused({ name: home().name })}{" "}
            <button type="button" class="link-button" onClick={() => void goTo(home().id)}>
              {m.scene_go_to_party()}
            </button>
          </p>
        )}
      </Show>
      <Show when={error() ?? sceneProblem()}>
        <p class="stage__notice form-error">{error() ?? sceneProblem()}</p>
      </Show>
    </div>
  );
}
