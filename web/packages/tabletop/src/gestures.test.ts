import { describe, expect, it } from "vitest";
import { Gestures, wheelFactor } from "./gestures";

describe("gestures", () => {
  it("drags with one pointer, and ignores one that isn't pressed", () => {
    const gestures = new Gestures();
    expect(gestures.move(1, 5, 5)).toBeUndefined();
    gestures.down(1, 10, 10);
    expect(gestures.move(1, 15, 8)).toEqual({ dx: 5, dy: -2, factor: 1, x: 15, y: 8 });
    gestures.up(1);
    expect(gestures.active).toBe(false);
    expect(gestures.move(1, 20, 20)).toBeUndefined();
  });

  it("pinches around the middle of two fingers", () => {
    const gestures = new Gestures();
    gestures.down(1, 100, 100);
    gestures.down(2, 200, 100);
    expect(gestures.move(2, 300, 100)).toEqual({ dx: 50, dy: 0, factor: 2, x: 200, y: 100 });
  });

  it("doesn't jump when a finger lands or lifts", () => {
    const gestures = new Gestures();
    gestures.down(1, 100, 100);
    gestures.down(2, 300, 300);
    expect(gestures.move(1, 100, 100)).toMatchObject({ dx: 0, dy: 0, factor: 1 });
    gestures.up(1);
    expect(gestures.move(2, 301, 300)).toMatchObject({ dx: 1, dy: 0, factor: 1 });
  });

  it("zooms in with the wheel up, by a similar step in every browser", () => {
    const pixels = wheelFactor({ deltaY: -100, deltaMode: 0, ctrlKey: false });
    const lines = wheelFactor({ deltaY: -3, deltaMode: 1, ctrlKey: false });
    expect(pixels).toBeGreaterThan(1.1);
    expect(pixels).toBeLessThan(1.3);
    expect(lines).toBeCloseTo(pixels, 1);
    expect(wheelFactor({ deltaY: 100, deltaMode: 0, ctrlKey: false })).toBeCloseTo(1 / pixels);
    // One notch with Ctrl isn't a pinch.
    expect(wheelFactor({ deltaY: -100, deltaMode: 0, ctrlKey: true })).toBe(pixels);
  });
});
