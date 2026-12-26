// The view over the world. World coordinates are in grid cells (crates/geometry); screen
// ones are CSS pixels from the canvas's top-left corner.

export interface Camera {
  /** The world point at the center of the canvas. */
  readonly x: number;
  readonly y: number;
  /** 1 = 100 %: a cell takes `CELL_PIXELS`. */
  readonly zoom: number;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

export interface WorldRect {
  readonly minX: number;
  readonly minY: number;
  readonly maxX: number;
  readonly maxY: number;
}

/** A cell's side at 100 % zoom. */
export const CELL_PIXELS = 70;
/** As far out as cells are still easy to tell apart: about 10 pixels each. */
export const MIN_ZOOM = 0.15;
export const MAX_ZOOM = 5;

export function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/** The part of the world on screen. */
export function visibleRect(camera: Camera, size: Size): WorldRect {
  const scale = camera.zoom * CELL_PIXELS;
  const halfWidth = size.width / 2 / scale;
  const halfHeight = size.height / 2 / scale;
  return {
    minX: camera.x - halfWidth,
    minY: camera.y - halfHeight,
    maxX: camera.x + halfWidth,
    maxY: camera.y + halfHeight,
  };
}

/** Moves the world by this many pixels, as if grabbed. */
export function panBy(camera: Camera, dx: number, dy: number): Camera {
  const scale = camera.zoom * CELL_PIXELS;
  return { ...camera, x: camera.x - dx / scale, y: camera.y - dy / scale };
}

/** Zooms, keeping the world point under the screen point (`px`, `py`) where it is. */
export function zoomAt(camera: Camera, size: Size, px: number, py: number, zoom: number): Camera {
  const next = clampZoom(zoom);
  const dx = px - size.width / 2;
  const dy = py - size.height / 2;
  const shift = (1 / camera.zoom - 1 / next) / CELL_PIXELS;
  return { x: camera.x + dx * shift, y: camera.y + dy * shift, zoom: next };
}

/** Shows the whole rectangle, centered, with a margin around it. */
export function fitRect(rect: WorldRect, size: Size, margin = 24): Camera {
  const width = Math.max(1, size.width - 2 * margin);
  const height = Math.max(1, size.height - 2 * margin);
  const zoom = Math.min(width / (rect.maxX - rect.minX), height / (rect.maxY - rect.minY));
  return {
    x: (rect.minX + rect.maxX) / 2,
    y: (rect.minY + rect.maxY) / 2,
    zoom: clampZoom(zoom / CELL_PIXELS),
  };
}
