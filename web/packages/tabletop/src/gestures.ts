/** How far the world should move and zoom, around a screen point. */
export interface Movement {
  readonly dx: number;
  readonly dy: number;
  /** Multiplies the zoom. */
  readonly factor: number;
  readonly x: number;
  readonly y: number;
}

interface Point {
  readonly x: number;
  readonly y: number;
}

/** Turns pressed pointers into movements: one drags, two drag and pinch. */
export class Gestures {
  readonly #pointers = new Map<number, Point>();

  get active(): boolean {
    return this.#pointers.size > 0;
  }

  down(id: number, x: number, y: number): void {
    this.#pointers.set(id, { x, y });
  }

  up(id: number): void {
    this.#pointers.delete(id);
  }

  /** `undefined` if this pointer isn't pressed. */
  move(id: number, x: number, y: number): Movement | undefined {
    if (!this.#pointers.has(id)) return undefined;
    const before = this.#hand();
    this.#pointers.set(id, { x, y });
    const after = this.#hand();
    return {
      dx: after.x - before.x,
      dy: after.y - before.y,
      // Fingers on the same spot have no distance to compare.
      factor: before.spread > 0 && after.spread > 0 ? after.spread / before.spread : 1,
      x: after.x,
      y: after.y,
    };
  }

  /** The pointers' center, and their average distance to it. */
  #hand(): Point & { spread: number } {
    const points = [...this.#pointers.values()];
    const mean = (value: (point: Point) => number) =>
      points.reduce((sum, point) => sum + value(point), 0) / points.length;
    const x = mean((point) => point.x);
    const y = mean((point) => point.y);
    return { x, y, spread: mean((point) => Math.hypot(point.x - x, point.y - y)) };
  }
}

/** The zoom factor of a wheel event. Trackpad pinches arrive as small Ctrl+wheel steps. */
export function wheelFactor(event: Pick<WheelEvent, "deltaY" | "deltaMode" | "ctrlKey">): number {
  // Lines (Firefox) and pages, in pixels.
  const unit = event.deltaMode === 1 ? 33 : event.deltaMode === 2 ? 400 : 1;
  const pixels = Math.max(-240, Math.min(240, event.deltaY * unit));
  // A mouse wheel with Ctrl held still sends big steps: don't jump.
  const speed = event.ctrlKey && Math.abs(pixels) < 50 ? 0.01 : 0.0018;
  return Math.exp(-pixels * speed);
}
