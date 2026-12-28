// What the renderer shows, as the host describes it, and where things are on it. All in
// world coordinates: grid cells.

import type { WorldRect } from "./camera";

export interface ImageRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** Where an image goes. */
export interface ImageMove {
  readonly id: string;
  readonly rect: ImageRect;
}

export interface TabletopImage {
  readonly id: string;
  /** What to ask `loadImage` for. */
  readonly assetId: string;
  /** The tokens are drawn above the map and the grid. */
  readonly layer: "map" | "tokens";
  /** Lowest first within a layer; by id where equal. */
  readonly z: number;
  readonly rect: ImageRect;
  /** Can be selected, but not moved or resized. */
  readonly locked: boolean;
}

export interface TabletopScene {
  readonly id: string;
  /** `color` is `#rrggbb`, `opacity` 0 to 100. */
  readonly grid: { readonly color: string; readonly opacity: number };
  readonly images: readonly TabletopImage[];
}

export interface WorldPoint {
  readonly x: number;
  readonly y: number;
}

/** Clockwise from the top left. */
export type Corner = 0 | 1 | 2 | 3;

export function edges(rect: ImageRect): WorldRect {
  return {
    minX: rect.x,
    minY: rect.y,
    maxX: rect.x + rect.width,
    maxY: rect.y + rect.height,
  };
}

/** From `[minX, minY, maxX, maxY]`. */
export function fromEdges(values: Float64Array): ImageRect {
  const [minX = 0, minY = 0, maxX = 0, maxY = 0] = values;
  return { x: minX, y: minY, width: maxX - minX, height: maxY - minY };
}

/** From bottom to top. */
export function inDrawingOrder(images: readonly TabletopImage[]): TabletopImage[] {
  const layer = (image: TabletopImage) => (image.layer === "map" ? 0 : 1);
  return [...images].sort(
    (a, b) => layer(a) - layer(b) || a.z - b.z || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
  );
}

/** The topmost image at a point. `images` are in drawing order. */
export function imageAt(
  images: readonly TabletopImage[],
  { x, y }: WorldPoint,
): TabletopImage | undefined {
  return images.findLast(({ rect }) => {
    const { minX, minY, maxX, maxY } = edges(rect);
    return x >= minX && x <= maxX && y >= minY && y <= maxY;
  });
}

/**
 * What a selection box catches: the tokens it touches, but map images only when they are whole
 * in it, or every box over a map would catch the map. Locked images are never caught.
 */
export function imagesInBox(images: readonly TabletopImage[], box: WorldRect): TabletopImage[] {
  return images.filter((image) => {
    if (image.locked) return false;
    const { minX, minY, maxX, maxY } = edges(image.rect);
    return image.layer === "tokens"
      ? minX < box.maxX && maxX > box.minX && minY < box.maxY && maxY > box.minY
      : minX >= box.minX && maxX <= box.maxX && minY >= box.minY && maxY <= box.maxY;
  });
}

export function corners(rect: ImageRect): [WorldPoint, WorldPoint, WorldPoint, WorldPoint] {
  const { minX, minY, maxX, maxY } = edges(rect);
  return [
    { x: minX, y: minY },
    { x: maxX, y: minY },
    { x: maxX, y: maxY },
    { x: minX, y: maxY },
  ];
}

/** The corner within `reach` of a point, the closest one if several are. */
export function cornerAt(rect: ImageRect, point: WorldPoint, reach: number): Corner | undefined {
  let found: Corner | undefined;
  let closest = reach;
  for (const [index, corner] of corners(rect).entries()) {
    const distance = Math.max(Math.abs(corner.x - point.x), Math.abs(corner.y - point.y));
    if (distance <= closest) {
      found = index as Corner; // four corners: 0 to 3
      closest = distance;
    }
  }
  return found;
}

/** What "fit" shows: everything in the scene, and never less than some cells around it. */
export function bounds(images: readonly TabletopImage[]): WorldRect {
  const [halfWidth, halfHeight] = [12, 8];
  if (images.length === 0) {
    return { minX: -halfWidth, minY: -halfHeight, maxX: halfWidth, maxY: halfHeight };
  }
  const all = images.map((image) => edges(image.rect));
  const minX = Math.min(...all.map((each) => each.minX));
  const minY = Math.min(...all.map((each) => each.minY));
  const maxX = Math.max(...all.map((each) => each.maxX));
  const maxY = Math.max(...all.map((each) => each.maxY));
  const [x, y] = [(minX + maxX) / 2, (minY + maxY) / 2];
  return {
    minX: Math.min(minX, x - halfWidth),
    minY: Math.min(minY, y - halfHeight),
    maxX: Math.max(maxX, x + halfWidth),
    maxY: Math.max(maxY, y + halfHeight),
  };
}
