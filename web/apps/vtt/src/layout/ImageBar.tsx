import type { SceneImage, SceneImageChange } from "@leiqvtt/client-sdk";
import { Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { deleteImages, editScene, updateImages, viewedScene } from "../scenes";
import { selectedImageIds } from "../tabletop";

/** From bottom to top. */
export function selectedImages(): SceneImage[] {
  const ids = selectedImageIds();
  return (viewedScene()?.images ?? [])
    .filter((image) => ids.includes(image.id))
    .sort((a, b) => a.z - b.z || (a.id < b.id ? -1 : 1));
}

export function unlocked(images: SceneImage[]): SceneImage[] {
  return images.filter((image) => !image.locked);
}

/**
 * The GM's actions on the selected images. They leave out the locked ones, except for
 * unlocking, offered when all are locked. Undo is Ctrl+Z (SceneStage.tsx).
 */
export function ImageBar(props: { gameId: string }) {
  const free = () => unlocked(selectedImages());
  const change = (images: SceneImage[], request: Omit<SceneImageChange, "image_id">) =>
    void editScene(() =>
      updateImages(
        props.gameId,
        images.map((image) => ({ image_id: image.id, ...request })),
      ),
    );
  const noneFree = () => free().length === 0;
  return (
    <Show when={selectedImages().length > 0}>
      <div class="image-bar" role="toolbar" aria-label={m.map_image_actions()}>
        <Show when={selectedImages().length > 1}>
          <span class="image-bar__count">
            {m.map_images_selected({ count: selectedImages().length })}
          </span>
        </Show>
        <button
          type="button"
          class="btn btn--small"
          disabled={noneFree()}
          onClick={() => change(free(), { order: "front" })}
        >
          {m.map_image_front()}
        </button>
        <button
          type="button"
          class="btn btn--small"
          disabled={noneFree()}
          // The top one first, so they keep their own order.
          onClick={() => change(free().reverse(), { order: "back" })}
        >
          {m.map_image_back()}
        </button>
        <button
          type="button"
          class="btn btn--small"
          title={m.map_image_lock_hint()}
          onClick={() =>
            noneFree()
              ? change(selectedImages(), { locked: false })
              : change(free(), { locked: true })
          }
        >
          {noneFree() ? m.map_image_unlock() : m.map_image_lock()}
        </button>
        {/* No confirmation: Ctrl+Z brings them back. */}
        <button
          type="button"
          class="btn btn--small btn--danger"
          disabled={noneFree()}
          title={m.map_image_delete_shortcut()}
          onClick={() => {
            const ids = free().map((image) => image.id);
            void editScene(() => deleteImages(props.gameId, ids));
          }}
        >
          {m.map_image_delete()}
        </button>
      </div>
    </Show>
  );
}
