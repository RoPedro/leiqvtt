import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";
import { m } from "../paraglide/messages.js";
import { findScene, sceneErrorText, sceneList, scenesReady, viewedScene } from "../scenes";
import type { Role } from "../session";
import { mountTabletop, tabletop, tabletopState } from "../tabletop";

/** The map: the renderer's canvas, or why there is nothing on it. */
export function SceneCanvas(props: { role: Role }) {
  let host!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  onSettled(() => mountTabletop(host, canvas));
  createEffect(
    () => ({ table: tabletop(), sceneId: viewedScene()?.scene.id ?? null }),
    ({ table, sceneId }) => table?.setScene(sceneId),
  );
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
        aria-label={viewedScene()?.scene.name ?? m.canvas_label()}
      />
      <Show when={message()}>
        <p class="stage__placeholder">{message()}</p>
      </Show>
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
      <Show when={error()}>
        <p class="stage__notice form-error">{error()}</p>
      </Show>
    </div>
  );
}
