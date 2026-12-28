// Where images go while they are dragged, and where they land. World coordinates: grid cells.

import {
  type Corner,
  corners,
  edges,
  fromEdges,
  type ImageRect,
  type TabletopImage,
  type WorldPoint,
} from "./scene";

/** As in `crates/geometry-wasm`. */
const Snap = { free: 0, junctions: 1, cells: 2 } as const;
export type Snapping = (typeof Snap)[keyof typeof Snap];

/** Rectangles come back as `[minX, minY, maxX, maxY]`. */
export interface DragGeometry {
  snapRect(minX: number, minY: number, maxX: number, maxY: number, snap: Snapping): Float64Array;
  resizeRect(
    minX: number,
    minY: number,
    maxX: number,
    maxY: number,
    corner: number,
    x: number,
    y: number,
    proportional: boolean,
    snap: Snapping,
  ): Float64Array;
}

export type ImageRects = ReadonlyMap<string, ImageRect>;

export interface DragPlaces {
  /** Where the images are drawn during the drag. */
  readonly shown: ImageRects;
  /** Where they go if released now. */
  readonly landing: ImageRects;
}

/** Images being moved, or one being resized by a corner. */
export interface ImageDrag {
  readonly pointerId: number;
  /** The one under the pointer: it snaps, and the others keep their distance to it. */
  readonly image: TabletopImage;
  /** All of them, that one included. */
  readonly images: readonly TabletopImage[];
  /** Missing: it is being moved. */
  readonly corner: Corner | undefined;
  readonly from: WorldPoint;
  /** Missing until the pointer moved enough to be a drag. */
  places?: DragPlaces;
}

/**
 * Freely under the pointer, landing on the closest fit. Alt shows that fit during the drag,
 * Shift lets a resize change the proportions, and Alt+Shift leaves the grid out of it.
 */
export function dragPlaces(
  geometry: DragGeometry,
  drag: ImageDrag,
  to: WorldPoint,
  keys: { readonly alt: boolean; readonly shift: boolean },
): DragPlaces {
  const snapping = drag.image.layer === "map" ? Snap.junctions : Snap.cells;
  const at = (snap: Snapping) =>
    withOthers(drag, draggedRect(geometry, drag, to, !keys.shift, snap));
  const free = at(Snap.free);
  if (keys.alt && keys.shift) return { shown: free, landing: free };
  const landing = at(snapping);
  return { shown: keys.alt ? landing : free, landing };
}

/** The place of the image under the pointer. */
function draggedRect(
  geometry: DragGeometry,
  { image, corner, from }: ImageDrag,
  to: WorldPoint,
  proportional: boolean,
  snap: Snapping,
): ImageRect {
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  const { minX, minY, maxX, maxY } = edges(image.rect);
  if (corner === undefined) {
    return fromEdges(geometry.snapRect(minX + dx, minY + dy, maxX + dx, maxY + dy, snap));
  }
  // From where the corner was, not from where it was grabbed.
  const grabbed = corners(image.rect)[corner];
  const [x, y] = [grabbed.x + dx, grabbed.y + dy];
  return fromEdges(geometry.resizeRect(minX, minY, maxX, maxY, corner, x, y, proportional, snap));
}

/** The other images move as far as the one under the pointer. */
function withOthers({ image, images }: ImageDrag, rect: ImageRect): ImageRects {
  const [dx, dy] = [rect.x - image.rect.x, rect.y - image.rect.y];
  return new Map(
    images.map((each) => [
      each.id,
      each.id === image.id ? rect : { ...each.rect, x: each.rect.x + dx, y: each.rect.y + dy },
    ]),
  );
}
