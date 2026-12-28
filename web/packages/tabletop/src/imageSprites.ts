import { type Container, ImageSource, Sprite, Texture, type WebGLRenderer } from "pixi.js";
import type { ImageRect, TabletopImage } from "./scene";

/**
 * The scene's images on the graphics card. Each file is loaded once however often it is
 * used, and dropped as soon as nothing shows it: a large map takes 256 MB there.
 */
export class ImageSprites {
  readonly #renderer: WebGLRenderer;
  readonly #layers: { readonly map: Container; readonly tokens: Container };
  readonly #load: (assetId: string) => Promise<Blob>;
  readonly #loaded: () => void;
  readonly #sprites = new Map<string, Sprite>();
  /** By asset; `null` while loading, or if it failed. */
  readonly #textures = new Map<string, Texture | null>();
  #images: readonly TabletopImage[] = [];
  /** Changes when what was asked for no longer matters. */
  #generation = 0;

  constructor(
    renderer: WebGLRenderer,
    layers: { map: Container; tokens: Container },
    load: (assetId: string) => Promise<Blob>,
    loaded: () => void,
  ) {
    this.#renderer = renderer;
    this.#layers = layers;
    this.#load = load;
    this.#loaded = loaded;
  }

  /** Shows these images, given from bottom to top. */
  show(images: readonly TabletopImage[]): void {
    this.#images = images;
    const ids = new Set(images.map((image) => image.id));
    for (const [id, sprite] of this.#sprites) {
      if (ids.has(id)) continue;
      sprite.destroy();
      this.#sprites.delete(id);
    }
    for (const image of images) {
      let sprite = this.#sprites.get(image.id);
      if (!sprite) {
        sprite = new Sprite(Texture.EMPTY);
        this.#sprites.set(image.id, sprite);
      }
      this.#layers[image.layer].addChild(sprite); // moves it to the top if it is there
      if (!this.#textures.has(image.assetId)) void this.#fetch(image.assetId);
    }
    this.#assign();
    const used = new Set(images.map((image) => image.assetId));
    for (const [assetId, texture] of this.#textures) {
      if (used.has(assetId)) continue;
      texture?.destroy(true);
      this.#textures.delete(assetId);
    }
  }

  /** `preview`: where the images being dragged are, by id, instead of their places. */
  layout(preview: ReadonlyMap<string, ImageRect>): void {
    for (const image of this.#images) {
      const sprite = this.#sprites.get(image.id);
      if (!sprite?.visible) continue;
      const rect = preview.get(image.id) ?? image.rect;
      sprite.position.set(rect.x, rect.y);
      sprite.setSize(rect.width, rect.height);
    }
  }

  /** After the browser took the graphics memory back: everything has to be sent again. */
  reload(): void {
    this.clear();
    this.show(this.#images);
  }

  clear(): void {
    this.#generation += 1;
    for (const sprite of this.#sprites.values()) sprite.destroy();
    this.#sprites.clear();
    for (const texture of this.#textures.values()) texture?.destroy(true);
    this.#textures.clear();
  }

  #assign(): void {
    for (const image of this.#images) {
      const sprite = this.#sprites.get(image.id);
      const texture = this.#textures.get(image.assetId);
      if (!sprite) continue;
      sprite.texture = texture ?? Texture.EMPTY;
      sprite.visible = texture != null;
    }
  }

  async #fetch(assetId: string): Promise<void> {
    const generation = this.#generation;
    const wanted = () => generation === this.#generation && this.#textures.has(assetId);
    this.#textures.set(assetId, null);
    try {
      const blob = await this.#load(assetId);
      if (!wanted()) return;
      const bitmap = await this.#decode(blob);
      if (!wanted() || this.#textures.get(assetId)) {
        bitmap.close();
        return;
      }
      const source = new ImageSource({
        resource: bitmap,
        autoGenerateMipmaps: true, // or large maps shimmer when zoomed out
        scaleMode: "linear",
        mipmapFilter: "linear",
      });
      // The picture is freed right after it is sent, so it can't be sent a second time.
      source.autoGarbageCollect = false;
      this.#renderer.texture.initSource(source);
      bitmap.close();
      this.#textures.set(assetId, new Texture({ source }));
      this.#assign();
      this.#loaded();
    } catch (error) {
      console.error(`image ${assetId} could not be shown:`, error);
      // So that it is tried again the next time the scene changes.
      if (wanted()) this.#textures.delete(assetId);
    }
  }

  /** Shrinks what this graphics card can't hold. */
  async #decode(blob: Blob): Promise<ImageBitmap> {
    const { gl } = this.#renderer;
    const most = gl.getParameter(gl.MAX_TEXTURE_SIZE) as number;
    const bitmap = await createImageBitmap(blob);
    const scale = most / Math.max(bitmap.width, bitmap.height);
    if (scale >= 1) return bitmap;
    const smaller = await createImageBitmap(bitmap, {
      resizeWidth: Math.floor(bitmap.width * scale),
      resizeHeight: Math.floor(bitmap.height * scale),
      resizeQuality: "high",
    });
    bitmap.close();
    return smaller;
  }
}
