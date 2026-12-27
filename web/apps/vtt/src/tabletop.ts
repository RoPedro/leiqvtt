// The app's side of the tabletop renderer (web/packages/tabletop): loads it, gives it the
// geometry WASM, and shares it between the canvas and the zoom controls.

import type { ImageMove, Tabletop } from "@leiqvtt/tabletop";
import { createSignal } from "solid-js";
import { api } from "./api";

type State = "loading" | "ready" | "failed";

const [tabletop, setTabletop] = createSignal<Tabletop | null>(null);
const [state, setState] = createSignal<State>("loading");
const [zoom, setZoom] = createSignal(1);

const [selected, setSelected] = createSignal<readonly string[]>([]);

export { selected as selectedImageIds, state as tabletopState, tabletop, zoom as tabletopZoom };

/**
 * Starts the renderer on a canvas that fills `host`, and keeps their sizes equal. Returns
 * how to stop it. The code loads here and not with the page: signing in doesn't need it.
 */
export function mountTabletop(
  host: HTMLElement,
  canvas: HTMLCanvasElement,
  onMoveImages: (moves: readonly ImageMove[]) => void,
): () => void {
  let stopped = false;
  let stop = () => {};
  const start = async () => {
    const [renderer, geometry] = await Promise.all([
      import("@leiqvtt/tabletop"),
      import("@leiqvtt/geometry-wasm"),
    ]);
    await geometry.loadGeometry();
    if (stopped) return;
    const table = await renderer.createTabletop(canvas, {
      geometry,
      onZoom: setZoom,
      loadImage: (assetId) => api.assetBlob(assetId),
      onSelect: setSelected,
      onMoveImages,
    });
    if (stopped) {
      table.dispose();
      return;
    }
    const observer = new ResizeObserver(() =>
      table.resize(host.clientWidth, host.clientHeight, window.devicePixelRatio),
    );
    observer.observe(host);
    stop = () => {
      observer.disconnect();
      setTabletop(null);
      setSelected([]);
      table.dispose();
    };
    setTabletop(table);
    setState("ready");
  };
  setState("loading");
  start().catch((error: unknown) => {
    console.error("the map could not start:", error);
    if (!stopped) setState("failed");
  });
  return () => {
    stopped = true;
    stop();
  };
}
