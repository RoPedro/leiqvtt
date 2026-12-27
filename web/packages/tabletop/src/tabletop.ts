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
  zoomAt,
} from "./camera";
import { Gestures, wheelFactor } from "./gestures";
import { ImageSprites } from "./imageSprites";
import { Marquee } from "./marquee";
import {
  bounds,
  type Corner,
  cornerAt,
  corners,
  edges,
  fromEdges,
  type ImageMove,
  type ImageRect,
  imageAt,
  imagesInBox,
  inDrawingOrder,
  type TabletopImage,
  type TabletopScene,
  type WorldPoint,
} from "./scene";

/** What the renderer needs from `crates/geometry`; the host passes the WASM module. */
export interface TabletopGeometry {
  squareGridLines(minX: number, minY: number, maxX: number, maxY: number): Float64Array;
  /** Rectangles come back as `[minX, minY, maxX, maxY]`. `snap` is a {@link Snap}. */
  snapRect(minX: number, minY: number, maxX: number, maxY: number, snap: number): Float64Array;
  resizeRect(
    minX: number,
    minY: number,
    maxX: number,
    maxY: number,
    corner: number,
    x: number,
    y: number,
    proportional: boolean,
    snap: number,
  ): Float64Array;
}

/** As in `crates/geometry-wasm`. */
const Snap = { free: 0, junctions: 1, cells: 2 } as const;

/**
 * What dragging with the main button does: `select` draws a selection box, `move` moves the
 * map. The other mouse buttons and fingers move the map with both.
 */
export type TabletopTool = "select" | "move";

export interface TabletopOptions {
  geometry: TabletopGeometry;
  /** The zoom changed (1 = 100 %), by the user or by a call. */
  onZoom?: (zoom: number) => void;
  /** The file of an image. */
  loadImage: (assetId: string) => Promise<Blob>;
  /** The images the user has selected now, maybe none. */
  onSelect?: (imageIds: readonly string[]) => void;
  /** The user moved images, or resized one. They stay there until the host says otherwise. */
  onMoveImages?: (moves: readonly ImageMove[]) => void;
}

const NO_PREVIEW: ReadonlyMap<string, ImageRect> = new Map();

/** Images being moved, or one being resized by a corner. */
interface ImageDrag {
  readonly pointerId: number;
  /** The one under the pointer: it snaps, and the others keep their distance to it. */
  readonly image: TabletopImage;
  /** All of them, that one included. */
  readonly images: readonly TabletopImage[];
  /** Missing: it is being moved. */
  readonly corner: Corner | undefined;
  readonly from: WorldPoint;
  /** Missing until the pointer moved enough to be a drag. */
  rects?: ReadonlyMap<string, ImageRect>;
}

/** A press that selects what is under it, unless it becomes a drag. */
interface Tap {
  readonly pointerId: number;
  readonly x: number;
  readonly y: number;
  /** With Shift: adds to the selection, or takes from it. */
  readonly adds: boolean;
}

const SELECTION_COLOR = 0xe0a43a;
/** Sharper than this costs a lot on weak graphics cards and is hard to see. */
const MAX_PIXEL_RATIO = 2;
/** The arrow keys' step, and the zoom of the + and - keys. */
const KEY_PAN = 80;
const KEY_ZOOM = 1.25;
/** In pixels: the corner squares, how close is on them, and what still is a click. */
const HANDLE = 9;
const HANDLE_REACH = 9;
const TAP_SLOP = 4;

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
  /** In world coordinates; the grid is drawn between them. */
  readonly #map = new Container();
  readonly #tokens = new Container();
  readonly #sprites: ImageSprites;
  readonly #grid = new Graphics();
  readonly #selection = new Graphics();
  readonly #gestures = new Gestures();
  readonly #listeners = new AbortController();
  /** Where each scene was left, so coming back to one doesn't lose the place. */
  readonly #cameras = new Map<string, Camera>();
  #size: Size = { width: 0, height: 0 };
  #scene: TabletopScene | null = null;
  /** The scene's, from bottom to top. */
  #images: TabletopImage[] = [];
  #editable = false;
  #selected: readonly string[] = [];
  #drag: ImageDrag | null = null;
  #tap: Tap | null = null;
  #tool: TabletopTool = "move";
  #marquee: { box: Marquee; pointerId: number; adds: boolean } | null = null;
  #frame = 0;

  /** Use {@link createTabletop}. */
  constructor(canvas: HTMLCanvasElement, renderer: WebGLRenderer, options: TabletopOptions) {
    this.#canvas = canvas;
    this.#renderer = renderer;
    this.#options = options;
    this.#stage.addChild(this.#map, this.#grid, this.#tokens, this.#selection);
    this.#sprites = new ImageSprites(
      renderer,
      { map: this.#map, tokens: this.#tokens },
      options.loadImage,
      () => this.#requestDraw(),
    );
    this.#listen();
  }

  /** The canvas's size in CSS pixels. What was at the center stays there. */
  resize(width: number, height: number, pixelRatio: number): void {
    if (width <= 0 || height <= 0) return;
    this.#size = { width, height };
    this.#renderer.resize(width, height, Math.min(MAX_PIXEL_RATIO, pixelRatio));
    if (this.#scene && !this.#camera) this.fit();
    // Resizing clears the canvas: draw now, not a frame later.
    this.#draw();
  }

  /**
   * Shows a scene, or its changes. Another scene opens where it was left, or whole the first
   * time. `null` shows nothing.
   */
  setScene(scene: TabletopScene | null): void {
    const another = scene?.id !== this.#scene?.id;
    this.#scene = scene;
    this.#images = inDrawingOrder(scene?.images ?? []);
    if (another) {
      this.#marquee = null;
      this.#drag = null;
      this.#tap = null;
      this.#select([]);
      const camera = this.#camera;
      if (camera) this.#look(camera);
      else if (scene && this.#size.width > 0) this.fit();
    }
    // What was being dragged may be gone, or locked, by someone else.
    const draggable = ({ id }: TabletopImage) =>
      this.#images.some((image) => image.id === id && !image.locked);
    if (!this.#drag?.images.every(draggable)) this.#drag = null;
    this.#select(this.#selectedImages.map((image) => image.id));
    this.#sprites.show(this.#images);
    this.#requestDraw();
  }

  /** Whether the user may select, move and resize images. */
  setEditable(editable: boolean): void {
    this.#editable = editable;
    if (!editable) {
      this.#drag = null;
      this.#select([]);
    }
  }

  /** The place on the map under a point of the page, or nothing without a scene. */
  worldAt(clientX: number, clientY: number): WorldPoint | null {
    const camera = this.#camera;
    if (!camera) return null;
    const box = this.#canvas.getBoundingClientRect();
    return this.#toWorld(camera, { x: clientX - box.left, y: clientY - box.top });
  }

  setTool(tool: TabletopTool): void {
    this.#tool = tool;
    this.#canvas.dataset.tool = tool;
    this.#endMarquee();
    this.#drag = null;
    if (tool !== "select") this.#select([]);
    this.#requestDraw();
  }

  /** Shows everything in the scene. */
  fit(): void {
    this.#look(fitRect(bounds(this.#images), this.#size));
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
    this.#sprites.clear();
    this.#stage.destroy({ children: true });
    this.#renderer.destroy();
  }

  get #camera(): Camera | undefined {
    return this.#scene ? this.#cameras.get(this.#scene.id) : undefined;
  }

  get #selectedImages(): TabletopImage[] {
    return this.#images.filter((image) => this.#selected.includes(image.id));
  }

  #select(ids: readonly string[]): void {
    const same = ids.length === this.#selected.length;
    if (same && ids.every((id) => this.#selected.includes(id))) return;
    this.#selected = ids;
    this.#options.onSelect?.(ids);
    this.#requestDraw();
  }

  #click(image: TabletopImage | undefined, adds: boolean): void {
    if (!adds) this.#select(image ? [image.id] : []);
    else if (image) {
      const others = this.#selected.filter((id) => id !== image.id);
      this.#select(others.length < this.#selected.length ? others : [...others, image.id]);
    }
  }

  #toWorld(camera: Camera, at: { x: number; y: number }): WorldPoint {
    const { minX, minY } = visibleRect(camera, this.#size);
    const scale = camera.zoom * CELL_PIXELS;
    return { x: minX + at.x / scale, y: minY + at.y / scale };
  }

  #look(camera: Camera): void {
    if (!this.#scene) return;
    this.#cameras.set(this.#scene.id, camera);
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
    this.#drawImages();
    this.#drawGrid();
    this.#drawSelection();
    this.#renderer.render(this.#stage);
    Ticker.system.update();
  }

  #drawImages(): void {
    const camera = this.#camera;
    if (!camera) return;
    const scale = camera.zoom * CELL_PIXELS;
    const { minX, minY } = visibleRect(camera, this.#size);
    for (const layer of [this.#map, this.#tokens]) {
      layer.scale.set(scale);
      layer.position.set(-minX * scale, -minY * scale);
    }
    this.#sprites.layout(this.#drag?.rects ?? NO_PREVIEW);
  }

  /** In screen pixels, not world ones: lines stay one sharp pixel wide at every zoom. */
  #drawGrid(): void {
    this.#grid.clear();
    const camera = this.#camera;
    if (!camera || !this.#scene) return;
    const { color, opacity } = this.#scene.grid;
    if (opacity === 0) return;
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
    this.#grid.fill({ color, alpha: opacity / 100 });
  }

  #drawSelection(): void {
    this.#selection.clear();
    const camera = this.#camera;
    if (camera) for (const image of this.#selectedImages) this.#drawSelected(camera, image);
    const box = camera && this.#marquee?.box.box(camera, this.#size);
    if (!box) return;
    this.#selection
      .rect(box.x, box.y, box.width, box.height)
      .fill({ color: SELECTION_COLOR, alpha: 0.12 })
      .stroke({ color: SELECTION_COLOR, width: 1 });
  }

  /** The outline of a selected image. Alone, it has squares on the corners that resize it. */
  #drawSelected(camera: Camera, image: TabletopImage): void {
    const scale = camera.zoom * CELL_PIXELS;
    const view = visibleRect(camera, this.#size);
    const rect = this.#drag?.rects?.get(image.id) ?? image.rect;
    const x = (rect.x - view.minX) * scale;
    const y = (rect.y - view.minY) * scale;
    this.#selection
      .rect(x, y, rect.width * scale, rect.height * scale)
      .stroke({ color: SELECTION_COLOR, width: 2, alpha: image.locked ? 0.6 : 1 });
    if (image.locked || this.#selected.length > 1) return;
    for (const corner of corners(rect)) {
      this.#selection.rect(
        (corner.x - view.minX) * scale - HANDLE / 2,
        (corner.y - view.minY) * scale - HANDLE / 2,
        HANDLE,
        HANDLE,
      );
    }
    this.#selection.fill(0xffffff).stroke({ color: SELECTION_COLOR, width: 1 });
  }

  /** The corner of the selected image at a place, if it can be resized. */
  #handleAt(camera: Camera, at: WorldPoint): Corner | undefined {
    const [image, another] = this.#selectedImages;
    if (!image || another || image.locked) return undefined;
    return cornerAt(image.rect, at, HANDLE_REACH / (camera.zoom * CELL_PIXELS));
  }

  /** Starts moving or resizing what is there, if anything can be. The selection moves as one. */
  #startDrag(camera: Camera, pointerId: number, from: WorldPoint): boolean {
    const corner = this.#handleAt(camera, from);
    const image = corner === undefined ? imageAt(this.#images, from) : this.#selectedImages[0];
    if (!image || image.locked) return false;
    if (!this.#selected.includes(image.id)) this.#select([image.id]);
    const images = this.#selectedImages.filter((each) => !each.locked);
    this.#drag = { pointerId, image, images, corner, from };
    return true;
  }

  #moveDrag(drag: ImageDrag, camera: Camera, to: WorldPoint, event: PointerEvent): void {
    const [dx, dy] = [to.x - drag.from.x, to.y - drag.from.y];
    if (!drag.rects && Math.hypot(dx, dy) * camera.zoom * CELL_PIXELS < TAP_SLOP) return;
    const { minX, minY, maxX, maxY } = edges(drag.image.rect);
    const snapping = drag.image.layer === "map" ? Snap.junctions : Snap.cells;
    const snap = event.altKey ? Snap.free : snapping;
    const { geometry } = this.#options;
    const rect = fromEdges(
      drag.corner === undefined
        ? geometry.snapRect(minX + dx, minY + dy, maxX + dx, maxY + dy, snap)
        : geometry.resizeRect(
            minX,
            minY,
            maxX,
            maxY,
            drag.corner,
            // From where the corner was, not from where it was grabbed.
            corners(drag.image.rect)[drag.corner].x + dx,
            corners(drag.image.rect)[drag.corner].y + dy,
            !event.shiftKey,
            snap,
          ),
    );
    const { x, y } = drag.image.rect;
    drag.rects = new Map(
      drag.images.map((image) => [
        image.id,
        image.id === drag.image.id
          ? rect
          : {
              ...image.rect,
              x: image.rect.x + rect.x - x,
              y: image.rect.y + rect.y - y,
            },
      ]),
    );
    this.#requestDraw();
  }

  #endDrag(drag: ImageDrag): void {
    this.#drag = null;
    this.#requestDraw();
    const { image, rects } = drag;
    const rect = rects?.get(image.id);
    if (!rects || !rect) return;
    const { x, y, width, height } = image.rect;
    if (rect.x === x && rect.y === y && rect.width === width && rect.height === height) return;
    // Shown there at once; the host's next `setScene` has the last word.
    this.#images = this.#images.map((each) => ({
      ...each,
      rect: rects.get(each.id) ?? each.rect,
    }));
    this.#sprites.show(this.#images);
    this.#options.onMoveImages?.([...rects].map(([id, at]) => ({ id, rect: at })));
  }

  /** What the pointer would do here, for the cursor. */
  #hover(camera: Camera, at: WorldPoint): void {
    const corner = this.#drag ? this.#drag.corner : this.#handleAt(camera, at);
    const image = this.#drag?.image ?? imageAt(this.#images, at);
    let hover = "";
    if (corner !== undefined) hover = corner % 2 === 0 ? "resize-down" : "resize-up";
    else if (image && !image.locked) hover = "move";
    if (this.#canvas.dataset.hover !== hover) this.#canvas.dataset.hover = hover;
  }

  /** Selects what the box caught. A mere click selects nothing here: that is a tap. */
  #catch({ box, adds }: { box: Marquee; adds: boolean }): void {
    const camera = this.#camera;
    const screen = camera && this.#editable && box.box(camera, this.#size);
    if (!screen) return;
    const { x: minX, y: minY } = this.#toWorld(camera, screen);
    const { x: maxX, y: maxY } = this.#toWorld(camera, {
      x: screen.x + screen.width,
      y: screen.y + screen.height,
    });
    const caught = imagesInBox(this.#images, { minX, minY, maxX, maxY }).map(({ id }) => id);
    this.#select(adds ? [...new Set([...this.#selected, ...caught])] : caught);
  }

  /** The box goes away, without selecting anything. */
  #endMarquee(): void {
    if (!this.#marquee) return;
    this.#marquee = null;
    this.#requestDraw();
  }

  #listen(): void {
    const canvas = this.#canvas;
    const { signal } = this.#listeners;
    canvas.addEventListener(
      "webglcontextrestored",
      () => {
        this.#sprites.reload();
        this.#requestDraw();
      },
      { signal },
    );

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
        if (!camera || this.#marquee || this.#drag) return;
        const { x, y } = this.#toCanvas(event);
        canvas.setPointerCapture(event.pointerId);
        const adds = event.shiftKey;
        if (this.#editable && this.#tool === "select" && event.button === 0) {
          // A second finger makes it a pinch.
          this.#tap = this.#gestures.active ? null : { pointerId: event.pointerId, x, y, adds };
          // With Shift, a press over an image can only be a click, unless it is on a corner:
          // there Shift stretches.
          const corner = this.#handleAt(camera, this.#toWorld(camera, { x, y }));
          if (
            (!adds || corner !== undefined) &&
            event.pointerType !== "touch" &&
            this.#startDrag(camera, event.pointerId, this.#toWorld(camera, { x, y }))
          ) {
            return;
          }
        }
        if (this.#tool === "select" && event.button === 0 && event.pointerType !== "touch") {
          const box = new Marquee(camera, this.#size, { x, y });
          this.#marquee = { box, pointerId: event.pointerId, adds };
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
        if (camera && this.#editable && this.#tool === "select") {
          this.#hover(camera, this.#toWorld(camera, { x, y }));
        }
        const tap = this.#tap;
        if (tap?.pointerId === event.pointerId) {
          if (Math.hypot(x - tap.x, y - tap.y) >= TAP_SLOP) this.#tap = null;
        }
        const drag = this.#drag;
        if (drag?.pointerId === event.pointerId) {
          if (camera) this.#moveDrag(drag, camera, this.#toWorld(camera, { x, y }), event);
          return;
        }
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
    canvas.addEventListener(
      "pointercancel",
      () => {
        this.#drag = null;
        this.#tap = null;
        this.#endMarquee();
      },
      { signal },
    );
    // Follows pointerup and pointercancel alike.
    canvas.addEventListener(
      "lostpointercapture",
      (event) => {
        const camera = this.#camera;
        const tap = this.#tap;
        if (camera && tap?.pointerId === event.pointerId) {
          this.#tap = null;
          this.#click(imageAt(this.#images, this.#toWorld(camera, tap)), tap.adds);
        }
        if (this.#drag?.pointerId === event.pointerId) this.#endDrag(this.#drag);
        if (this.#marquee?.pointerId === event.pointerId) {
          this.#catch(this.#marquee);
          this.#endMarquee();
        }
        this.#gestures.up(event.pointerId);
        if (!this.#gestures.active) delete canvas.dataset.dragging;
      },
      { signal },
    );
    canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
    canvas.addEventListener("keydown", (event) => this.#onKey(event), { signal });
    canvas.addEventListener(
      "keyup",
      (event) => {
        if (event.key === "Alt") event.preventDefault();
      },
      { signal },
    );
  }

  #onKey(event: KeyboardEvent): void {
    // Alt places freely: it must not open the browser's menu meanwhile.
    if (event.key === "Alt") event.preventDefault();
    // Ctrl with + - 0 is the browser's own zoom.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const camera = this.#camera;
    if (!camera) return;
    const pan = (dx: number, dy: number) => this.#look(panBy(camera, dx, dy));
    switch (event.key) {
      case "Escape":
        // One thing at a time: first what is being dragged, then the selection.
        if (this.#drag || this.#marquee) {
          this.#drag = null;
          this.#tap = null;
          this.#endMarquee();
          this.#requestDraw();
        } else {
          this.#select([]);
        }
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
