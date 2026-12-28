import { describe, expect, it } from "vitest";
import { CELL_PIXELS, fitRect, MAX_ZOOM, MIN_ZOOM, panBy, visibleRect, zoomAt } from "./camera";

const SIZE = { width: 1000, height: 600 };
/** The world point under a screen point. */
const under = (camera: Parameters<typeof visibleRect>[0], px: number, py: number) => {
  const view = visibleRect(camera, SIZE);
  const scale = camera.zoom * CELL_PIXELS;
  return { x: view.minX + px / scale, y: view.minY + py / scale };
};

describe("camera", () => {
  it("moves the world with the pointer", () => {
    const before = { x: 3, y: -2, zoom: 0.5 };
    const grabbed = under(before, 100, 100);
    const after = under(panBy(before, 40, -25), 140, 75);
    expect(after.x).toBeCloseTo(grabbed.x);
    expect(after.y).toBeCloseTo(grabbed.y);
  });

  it("zooms around the pointer, within the limits", () => {
    const before = { x: 3, y: -2, zoom: 0.5 };
    for (const zoom of [0.8, 1000, 0]) {
      const after = zoomAt(before, SIZE, 900, 50, zoom);
      expect(after.zoom).toBe(Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom)));
      expect(under(after, 900, 50).x).toBeCloseTo(under(before, 900, 50).x);
      expect(under(after, 900, 50).y).toBeCloseTo(under(before, 900, 50).y);
    }
  });

  it("keeps cells at least 10 pixels wide at the farthest zoom", () => {
    const far = zoomAt({ x: 0, y: 0, zoom: 1 }, SIZE, 0, 0, 0);
    expect(far.zoom * CELL_PIXELS).toBeGreaterThanOrEqual(10);
  });

  it("fits a whole rectangle, centered", () => {
    for (const rect of [
      { minX: 0, minY: 0, maxX: 40, maxY: 5 },
      { minX: -3, minY: -20, maxX: 2, maxY: 30 },
    ]) {
      const camera = fitRect(rect, SIZE);
      const view = visibleRect(camera, SIZE);
      expect(camera.x).toBe((rect.minX + rect.maxX) / 2);
      expect(view.minX).toBeLessThan(rect.minX);
      expect(view.minY).toBeLessThan(rect.minY);
      expect(view.maxX).toBeGreaterThan(rect.maxX);
      expect(view.maxY).toBeGreaterThan(rect.maxY);
      // Just the margin is left over on the tighter side.
      const spare = Math.min(rect.minX - view.minX, rect.minY - view.minY);
      expect(spare * camera.zoom * CELL_PIXELS).toBeCloseTo(24);
    }
  });
});
