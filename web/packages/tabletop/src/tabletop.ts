// The server's Content-Security-Policy forbids eval, which PixiJS otherwise uses.
import "pixi.js/unsafe-eval";
// With `skipExtensionImports`, what we draw with is registered here. Left out on purpose:
// PixiJS's own events, accessibility and DOM layers.
import "pixi.js/graphics";
import { Container, Graphics, Ticker, WebGLRenderer } from "pixi.js";
import {
  type Camera,
  CELL_PIXELS,
  clampZoom,
  fitRect,
  panBy,
  type Size,
  visibleRect,
  type WorldRect,
  zoomAt,
} from "./camera";
import { Gestures, wheelFactor } from "./gestures";
import { Marquee } from "./marquee";

/** What the renderer needs from `crates/geometry`; the host passes the WASM module. */
export interface TabletopGeometry {
  squareGridLines(minX: number, minY: number, maxX: number, maxY: number): Float64Array;
}

/**
 * What dragging with the main button does: `select` draws a selection box, `move` moves the
 * map. The other mouse buttons and fingers move the map with both.
 */
export type TabletopTool = "select" | "move";

export interface TabletopOptions {
  geometry: TabletopGeometry;
  /** The zoom changed (1 = 100 %), by the user or by a call. */
  onZoom?: (zoom: number) => void;
}

/** What "fit" shows while a scene has nothing in it: some cells around the origin. */
const EMPTY_SCENE: WorldRect = { minX: -12, minY: -8, maxX: 12, maxY: 8 };
const GRID_COLOR = 0xffffff;
const GRID_ALPHA = 0.09;
const SELECTION_COLOR = 0xe0a43a;
/** Sharper than this costs a lot on weak graphics cards and is hard to see. */
const MAX_PIXEL_RATIO = 2;
/** The arrow keys' step, and the zoom of the + and - keys. */
const KEY_PAN = 80;
const KEY_ZOOM = 1.25;

// PixiJS keeps a loop running for its housekeeping. We draw only when something changes
// (AGENTS.md rule 10) and do the housekeeping then, in `#draw`.
Ticker.system.autoStart = false;
Ticker.system.stop();

/** Draws the tabletop on a canvas and handles its input. Rejects if WebGL doesn't work. */
export async function createTabletop(
  canvas: HTMLCanvasElement,
  options: TabletopOptions,
): Promise<Tabletop> {
  const renderer = new WebGLRenderer();
  await renderer.init({
    canvas,
    width: 1,
    height: 1,
    backgroundAlpha: 0, // the page's own background shows through
    antialias: false,
    preferWebGLVersion: 2,
    skipExtensionImports: true,
  });
  return new Tabletop(canvas, renderer, options);
}

export class Tabletop {
  readonly #canvas: HTMLCanvasElement;
  readonly #renderer: WebGLRenderer;
  readonly #options: TabletopOptions;
  readonly #stage = new Container();
  readonly #grid = new Graphics();
  readonly #selection = new Graphics();
  readonly #gestures = new Gestures();
  readonly #listeners = new AbortController();
  /** Where each scene was left, so coming back to one doesn't lose the place. */
  readonly #cameras = new Map<string, Camera>();
  #size: Size = { width: 0, height: 0 };
  #sceneId: string | null = null;
  #tool: TabletopTool = "move";
  #marquee: { box: Marquee; pointerId: number } | null = null;
  #frame = 0;

  /** Use {@link createTabletop}. */
  constructor(canvas: HTMLCanvasElement, renderer: WebGLRenderer, options: TabletopOptions) {
    this.#canvas = canvas;
    this.#renderer = renderer;
    this.#options = options;
    this.#stage.addChild(this.#grid, this.#selection);
    this.#listen();
  }

  /** The canvas's size in CSS pixels. What was at the center stays there. */
  resize(width: number, height: number, pixelRatio: number): void {
    if (width <= 0 || height <= 0) return;
    this.#size = { width, height };
    this.#renderer.resize(width, height, Math.min(MAX_PIXEL_RATIO, pixelRatio));
    if (this.#sceneId !== null && !this.#cameras.has(this.#sceneId)) this.fit();
    // Resizing clears the canvas: draw now, not a frame later.
    this.#draw();
  }

  /** Shows a scene where it was left, or whole the first time. `null` shows nothing. */
  setScene(id: string | null): void {
    if (id === this.#sceneId) return;
    this.#sceneId = id;
    this.#marquee = null;
    const camera = this.#camera;
    if (camera) this.#look(camera);
    else if (id !== null && this.#size.width > 0) this.fit();
    this.#requestDraw();
  }

  setTool(tool: TabletopTool): void {
    this.#tool = tool;
    this.#canvas.dataset.tool = tool;
    this.#endMarquee();
  }

  /** Shows everything in the scene. */
  fit(): void {
    this.#look(fitRect(EMPTY_SCENE, this.#size));
  }

  /** Zooms around the center of the canvas (1 = 100 %). */
  zoomTo(zoom: number): void {
    const { width, height } = this.#size;
    this.#zoomAt(width / 2, height / 2, zoom);
  }

  zoomBy(factor: number): void {
    const camera = this.#camera;
    if (camera) this.zoomTo(camera.zoom * factor);
  }

  dispose(): void {
    cancelAnimationFrame(this.#frame);
    this.#listeners.abort();
    this.#stage.destroy({ children: true });
    this.#renderer.destroy();
  }

  get #camera(): Camera | undefined {
    return this.#sceneId === null ? undefined : this.#cameras.get(this.#sceneId);
  }

  #look(camera: Camera): void {
    if (this.#sceneId === null) return;
    this.#cameras.set(this.#sceneId, camera);
    this.#options.onZoom?.(camera.zoom);
    this.#requestDraw();
  }

  #zoomAt(x: number, y: number, zoom: number): void {
    const camera = this.#camera;
    if (camera) this.#look(zoomAt(camera, this.#size, x, y, clampZoom(zoom)));
  }

  #requestDraw(): void {
    if (this.#frame === 0) this.#frame = requestAnimationFrame(() => this.#draw());
  }

  #draw(): void {
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    if (this.#size.width === 0) return;
    this.#drawGrid();
    this.#drawSelection();
    this.#renderer.render(this.#stage);
    Ticker.system.update();
  }

  /** In screen pixels, not world ones: lines stay one sharp pixel wide at every zoom. */
  #drawGrid(): void {
    this.#grid.clear();
    const camera = this.#camera;
    if (!camera) return;
    const scale = camera.zoom * CELL_PIXELS;
    const { minX, minY, maxX, maxY } = visibleRect(camera, this.#size);
    const lines = this.#options.geometry.squareGridLines(minX, minY, maxX, maxY);
    if (lines.length === 0) return;
    const ratio = this.#renderer.resolution;
    const line = Math.max(1, Math.round(ratio)) / ratio;
    const toPixel = (world: number, origin: number) =>
      Math.round((world - origin) * scale * ratio) / ratio;
    for (let i = 0; i + 3 < lines.length; i += 4) {
      const [x1 = 0, y1 = 0, x2 = 0] = lines.subarray(i, i + 3);
      if (x1 === x2) this.#grid.rect(toPixel(x1, minX), 0, line, this.#size.height);
      else this.#grid.rect(0, toPixel(y1, minY), this.#size.width, line);
    }
    this.#grid.fill({ color: GRID_COLOR, alpha: GRID_ALPHA });
  }

  #drawSelection(): void {
    this.#selection.clear();
    const camera = this.#camera;
    const box = camera && this.#marquee?.box.box(camera, this.#size);
    if (!box) return;
    this.#selection
      .rect(box.x, box.y, box.width, box.height)
      .fill({ color: SELECTION_COLOR, alpha: 0.12 })
      .stroke({ color: SELECTION_COLOR, width: 1 });
  }

  /** There is nothing to select until tokens exist (step 5): the box just goes away. */
  #endMarquee(): void {
    if (!this.#marquee) return;
    this.#marquee = null;
    this.#requestDraw();
  }

  #listen(): void {
    const canvas = this.#canvas;
    const { signal } = this.#listeners;
    canvas.addEventListener("webglcontextrestored", () => this.#requestDraw(), { signal });

    canvas.addEventListener(
      "wheel",
      (event) => {
        // Also keeps a trackpad pinch over the map from zooming the page.
        event.preventDefault();
        const camera = this.#camera;
        if (!camera) return;
        const { x, y } = this.#toCanvas(event);
        this.#zoomAt(x, y, camera.zoom * wheelFactor(event));
      },
      { signal, passive: false },
    );

    canvas.addEventListener(
      "pointerdown",
      (event) => {
        const camera = this.#camera;
        if (!camera || this.#marquee) return;
        const { x, y } = this.#toCanvas(event);
        canvas.setPointerCapture(event.pointerId);
        if (this.#tool === "select" && event.button === 0 && event.pointerType !== "touch") {
          const box = new Marquee(camera, this.#size, { x, y });
          this.#marquee = { box, pointerId: event.pointerId };
          return;
        }
        this.#gestures.down(event.pointerId, x, y);
        canvas.dataset.dragging = "";
      },
      { signal },
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        const { x, y } = this.#toCanvas(event);
        const camera = this.#camera;
        if (camera && this.#marquee?.pointerId === event.pointerId) {
          this.#marquee.box.move(camera, this.#size, { x, y });
          this.#requestDraw();
          return;
        }
        const movement = this.#gestures.move(event.pointerId, x, y);
        if (!movement || !camera) return;
        const moved = panBy(camera, movement.dx, movement.dy);
        this.#look(
          movement.factor === 1
            ? moved
            : zoomAt(moved, this.#size, movement.x, movement.y, moved.zoom * movement.factor),
        );
      },
      { signal },
    );
    // Follows pointerup and pointercancel alike.
    canvas.addEventListener(
      "lostpointercapture",
      (event) => {
        if (this.#marquee?.pointerId === event.pointerId) this.#endMarquee();
        this.#gestures.up(event.pointerId);
        if (!this.#gestures.active) delete canvas.dataset.dragging;
      },
      { signal },
    );
    canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
    canvas.addEventListener("keydown", (event) => this.#onKey(event), { signal });
  }

  #onKey(event: KeyboardEvent): void {
    // Ctrl with + - 0 is the browser's own zoom.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const camera = this.#camera;
    if (!camera) return;
    const pan = (dx: number, dy: number) => this.#look(panBy(camera, dx, dy));
    switch (event.key) {
      case "Escape":
        this.#endMarquee();
        break;
      case "ArrowLeft":
        pan(KEY_PAN, 0);
        break;
      case "ArrowRight":
        pan(-KEY_PAN, 0);
        break;
      case "ArrowUp":
        pan(0, KEY_PAN);
        break;
      case "ArrowDown":
        pan(0, -KEY_PAN);
        break;
      case "+":
      case "=": // the same key without Shift
        this.zoomBy(KEY_ZOOM);
        break;
      case "-":
        this.zoomBy(1 / KEY_ZOOM);
        break;
      case "0":
        this.fit();
        break;
      case "1":
        this.zoomTo(1);
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  #toCanvas(event: MouseEvent): { x: number; y: number } {
    const box = this.#canvas.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }
}
