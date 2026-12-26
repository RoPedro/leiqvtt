import { type Camera, CELL_PIXELS, type Size, visibleRect } from "./camera";

export interface Point {
  readonly x: number;
  readonly y: number;
}

/** Moving less than this is a shaky click, not a drag. */
const MIN_DRAG = 4;

/** The box dragged to select things. It starts at a place on the map, not on the screen. */
export class Marquee {
  readonly #start: Point;
  #end: Point;
  #dragged = false;

  constructor(camera: Camera, size: Size, at: Point) {
    const view = visibleRect(camera, size);
    const scale = camera.zoom * CELL_PIXELS;
    this.#start = { x: view.minX + at.x / scale, y: view.minY + at.y / scale };
    this.#end = at;
  }

  /** The pointer is here now, in screen pixels. */
  move(camera: Camera, size: Size, to: Point): void {
    this.#end = to;
    const start = this.#startOnScreen(camera, size);
    this.#dragged ||= Math.hypot(to.x - start.x, to.y - start.y) >= MIN_DRAG;
  }

  /** The box in screen pixels, or nothing while it is just a click. */
  box(camera: Camera, size: Size): { x: number; y: number; width: number; height: number } | null {
    if (!this.#dragged) return null;
    const start = this.#startOnScreen(camera, size);
    return {
      x: Math.min(start.x, this.#end.x),
      y: Math.min(start.y, this.#end.y),
      width: Math.abs(this.#end.x - start.x),
      height: Math.abs(this.#end.y - start.y),
    };
  }

  #startOnScreen(camera: Camera, size: Size): Point {
    const view = visibleRect(camera, size);
    const scale = camera.zoom * CELL_PIXELS;
    return { x: (this.#start.x - view.minX) * scale, y: (this.#start.y - view.minY) * scale };
  }
}
