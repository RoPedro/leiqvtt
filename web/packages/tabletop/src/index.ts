// The tabletop renderer (ARCHITECTURE.md §10.3). Knows nothing about the app around it: no
// UI framework, no stores, no network. The host passes what it needs and calls it.

export { MAX_ZOOM, MIN_ZOOM } from "./camera";
export type { ImageMove, ImageRect, TabletopImage, TabletopScene } from "./scene";
export {
  createTabletop,
  type Tabletop,
  type TabletopGeometry,
  type TabletopOptions,
  type TabletopTool,
} from "./tabletop";
