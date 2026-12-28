import { describe, expect, it } from "vitest";
import { type DragGeometry, dragPlaces, type ImageDrag, type Snapping } from "./imageDrag";
import type { ImageRect, TabletopImage } from "./scene";

/** Whole cells are enough here; the real snapping is tested in crates/geometry. */
const round = (value: number, snap: Snapping) => (snap === 0 ? value : Math.round(value));
const geometry: DragGeometry = {
  snapRect: (minX, minY, maxX, maxY, snap) => {
    const [x, y] = [round(minX, snap), round(minY, snap)];
    return Float64Array.of(x, y, x + maxX - minX, y + maxY - minY);
  },
  resizeRect: (minX, minY, _maxX, _maxY, _corner, x, y, _proportional, snap) =>
    Float64Array.of(minX, minY, round(x, snap), round(y, snap)),
};
const image = (id: string, x: number): TabletopImage => ({
  id,
  assetId: id,
  layer: "tokens",
  z: 0,
  rect: { x, y: 0, width: 1, height: 1 },
  locked: false,
});
const [grabbed, other] = [image("grabbed", 0), image("other", 3)];
const drag = (corner?: ImageDrag["corner"]): ImageDrag => ({
  pointerId: 1,
  image: grabbed,
  images: corner === undefined ? [grabbed, other] : [grabbed],
  corner,
  from: { x: 0.5, y: 0.5 },
});
const to = { x: 1.8, y: 0.9 };
const near = ({ x, y, width, height }: ImageRect) =>
  [x, y, width, height].map((value) => Number(value.toFixed(6)));
const places = (rects: ReadonlyMap<string, ImageRect>) => [...rects.values()].map(near);

describe("dragging images", () => {
  it("follows the pointer freely and lands on the closest fit", () => {
    const { shown, landing } = dragPlaces(geometry, drag(), to, { alt: false, shift: false });
    expect(places(shown)).toEqual([
      [1.3, 0.4, 1, 1],
      [4.3, 0.4, 1, 1],
    ]);
    expect(places(landing)).toEqual([
      [1, 0, 1, 1],
      [4, 0, 1, 1],
    ]);
  });

  it("already shows the closest fit with Alt", () => {
    const { shown, landing } = dragPlaces(geometry, drag(), to, { alt: true, shift: false });
    expect(places(shown)).toEqual(places(landing));
    expect(places(landing)[0]).toEqual([1, 0, 1, 1]);
  });

  it("resizes the same way", () => {
    const free = dragPlaces(geometry, drag(2), to, { alt: false, shift: true });
    expect(places(free.shown)).toEqual([[0, 0, 2.3, 1.4]]);
    expect(places(free.landing)).toEqual([[0, 0, 2, 1]]);
    const snapped = dragPlaces(geometry, drag(2), to, { alt: true, shift: false });
    expect(places(snapped.shown)).toEqual([[0, 0, 2, 1]]);
  });

  it("lands off the grid with Alt+Shift", () => {
    const keys = { alt: true, shift: true };
    const moved = dragPlaces(geometry, drag(), to, keys);
    expect(places(moved.landing)[0]).toEqual([1.3, 0.4, 1, 1]);
    expect(places(moved.shown)).toEqual(places(moved.landing));
    const resized = dragPlaces(geometry, drag(2), to, keys);
    expect(places(resized.landing)).toEqual([[0, 0, 2.3, 1.4]]);
  });
});
