import { describe, expect, it } from "vitest";
import {
  bounds,
  cornerAt,
  type ImageRect,
  imageAt,
  imagesInBox,
  inDrawingOrder,
  type TabletopImage,
} from "./scene";

const image = (id: string, rect: ImageRect, more: Partial<TabletopImage> = {}): TabletopImage => ({
  id,
  assetId: id,
  layer: "map",
  z: 0,
  rect,
  locked: false,
  ...more,
});
const square = (x: number, y: number, side: number): ImageRect => ({
  x,
  y,
  width: side,
  height: side,
});

describe("scene", () => {
  it("draws tokens over the map, then by z and id", () => {
    const at = square(0, 0, 1);
    const images = inDrawingOrder([
      image("token", at, { layer: "tokens", z: -5 }),
      image("b", at),
      image("front", at, { z: 3 }),
      image("a", at),
    ]);
    expect(images.map((each) => each.id)).toEqual(["a", "b", "front", "token"]);
  });

  it("catches the tokens a box touches, and only whole maps", () => {
    const token = (id: string, x: number, more: Partial<TabletopImage> = {}) =>
      image(id, square(x, 0, 1), { layer: "tokens", ...more });
    const images = [
      image("map", square(-10, -10, 20)),
      image("tile", square(1, 0, 1)),
      token("touched", 2.5),
      token("beside", 3),
      token("locked", 1, { locked: true }),
    ];
    const caught = (minX: number, minY: number, maxX: number, maxY: number) =>
      imagesInBox(images, { minX, minY, maxX, maxY }).map((each) => each.id);
    expect(caught(0, -1, 3, 0.5)).toEqual(["touched"]);
    expect(caught(0, -1, 3, 1)).toEqual(["tile", "touched"]);
    expect(caught(-11, -11, 11, 11)).toEqual(["map", "tile", "touched", "beside"]);
  });

  it("finds the topmost image at a point", () => {
    const images = [image("map", square(-10, -10, 20)), image("small", square(0, 0, 2))];
    expect(imageAt(images, { x: 1, y: 1 })?.id).toBe("small");
    expect(imageAt(images, { x: -1, y: 1 })?.id).toBe("map");
    expect(imageAt(images, { x: 11, y: 1 })).toBeUndefined();
  });

  it("finds the closest corner within reach", () => {
    const rect = { x: 0, y: 0, width: 4, height: 2 };
    expect(cornerAt(rect, { x: 0.1, y: -0.1 }, 0.2)).toBe(0);
    expect(cornerAt(rect, { x: 4, y: 0.1 }, 0.2)).toBe(1);
    expect(cornerAt(rect, { x: 3.9, y: 2.1 }, 0.2)).toBe(2);
    expect(cornerAt(rect, { x: 0, y: 2 }, 0.2)).toBe(3);
    expect(cornerAt(rect, { x: 2, y: 0 }, 0.2)).toBeUndefined();
    // Tiny on screen: every corner is within reach.
    expect(cornerAt(rect, { x: 3.5, y: 2 }, 50)).toBe(2);
  });

  it("fits everything, but doesn't blow up a lone token", () => {
    expect(bounds([])).toEqual({ minX: -12, minY: -8, maxX: 12, maxY: 8 });
    expect(bounds([image("a", square(100, 100, 1))])).toEqual({
      minX: 88.5,
      minY: 92.5,
      maxX: 112.5,
      maxY: 108.5,
    });
    const wide = bounds([image("a", square(0, 0, 40)), image("b", square(-20, 5, 2))]);
    expect(wide).toEqual({ minX: -20, minY: 0, maxX: 40, maxY: 40 });
  });
});
