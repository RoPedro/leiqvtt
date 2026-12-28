import { describe, expect, it } from "vitest";
import { zoomAt } from "./camera";
import { Marquee } from "./marquee";

const SIZE = { width: 1000, height: 600 };
const CAMERA = { x: 3, y: -2, zoom: 1 };

describe("marquee", () => {
  it("is a box whichever way it is dragged", () => {
    const marquee = new Marquee(CAMERA, SIZE, { x: 300, y: 200 });
    marquee.move(CAMERA, SIZE, { x: 250, y: 280 });
    const box = marquee.box(CAMERA, SIZE);
    expect(box?.x).toBeCloseTo(250);
    expect(box?.y).toBeCloseTo(200);
    expect(box?.width).toBeCloseTo(50);
    expect(box?.height).toBeCloseTo(80);
  });

  it("ignores a shaky click, but can shrink once dragged", () => {
    const marquee = new Marquee(CAMERA, SIZE, { x: 300, y: 200 });
    marquee.move(CAMERA, SIZE, { x: 302, y: 201 });
    expect(marquee.box(CAMERA, SIZE)).toBeNull();
    marquee.move(CAMERA, SIZE, { x: 340, y: 240 });
    marquee.move(CAMERA, SIZE, { x: 301, y: 200 });
    expect(marquee.box(CAMERA, SIZE)?.width).toBeCloseTo(1);
  });

  it("stays on the same place of the map when the view zooms", () => {
    const marquee = new Marquee(CAMERA, SIZE, { x: 300, y: 200 });
    marquee.move(CAMERA, SIZE, { x: 400, y: 300 });
    const box = marquee.box(zoomAt(CAMERA, SIZE, 400, 300, 2), SIZE);
    expect(box?.width).toBeCloseTo(200);
    expect(box?.x).toBeCloseTo(200);
  });
});
