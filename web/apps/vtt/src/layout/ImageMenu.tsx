import type { SceneImage, SceneImageChange } from "@leiqvtt/client-sdk";
import { onSettled, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { deleteImages, editScene, updateImages, viewedScene } from "../scenes";
import { closeImageMenu, imageMenu, selectedImageIds } from "../tabletop";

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

/** Deletes the unlocked ones. No confirmation: Ctrl+Z brings them back. */
export function deleteSelected(gameId: string): void {
  const ids = unlocked(selectedImages()).map((image) => image.id);
  if (ids.length > 0) void editScene(() => deleteImages(gameId, ids));
}

/** The GM's actions on the selected images, opened with a right click on one (tabletop.ts). */
export function ImageMenu(props: { gameId: string }) {
  const at = () => (selectedImages().length > 0 ? imageMenu() : null);
  return (
    <Show when={at()} keyed>
      {(where) => <OpenMenu at={where} gameId={props.gameId} />}
    </Show>
  );
}

const EDGE_GAP = 8;

/** At the pointer, but whole on the page. */
function placeMenu(menu: HTMLElement, at: { x: number; y: number }): void {
  const within = (start: number, size: number, page: number) =>
    `${Math.max(EDGE_GAP, Math.min(start, page - size - EDGE_GAP))}px`;
  menu.style.left = within(at.x, menu.offsetWidth, window.innerWidth);
  menu.style.top = within(at.y, menu.offsetHeight, window.innerHeight);
}

/** The arrows go around the items that can be chosen. */
function stepFocus(menu: HTMLElement, step: 1 | -1): void {
  const items = [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  const now = items.indexOf(document.activeElement as HTMLButtonElement);
  const next = now < 0 && step < 0 ? items.length - 1 : now + step;
  items[(next + items.length) % items.length]?.focus();
}

function OpenMenu(props: { at: { x: number; y: number }; gameId: string }) {
  let menu!: HTMLDivElement;
  onSettled(() => {
    const before = document.activeElement;
    placeMenu(menu, props.at);
    menu.focus();
    const closeOutside = (event: Event) => {
      if (!(event.target instanceof Node && menu.contains(event.target))) closeImageMenu();
    };
    // Capturing: the map's own handlers must not keep it open.
    const outside = ["pointerdown", "wheel"] as const;
    for (const type of outside) window.addEventListener(type, closeOutside, true);
    window.addEventListener("resize", closeImageMenu);
    window.addEventListener("blur", closeImageMenu);
    return () => {
      for (const type of outside) window.removeEventListener(type, closeOutside, true);
      window.removeEventListener("resize", closeImageMenu);
      window.removeEventListener("blur", closeImageMenu);
      // Back to the map, for its shortcuts, unless the user went elsewhere.
      const now = document.activeElement;
      const lost = now === document.body || menu.contains(now);
      if (lost && before instanceof HTMLElement) before.focus();
    };
  });
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown") stepFocus(menu, 1);
    else if (event.key === "ArrowUp") stepFocus(menu, -1);
    else if (event.key === "Escape" || event.key === "Tab") closeImageMenu();
    else if (event.key === "Delete") {
      closeImageMenu();
      deleteSelected(props.gameId);
    } else return;
    event.preventDefault();
  };
  return (
    <div
      ref={menu}
      class="image-menu"
      role="menu"
      tabindex="-1"
      aria-label={m.map_image_actions()}
      onKeyDown={onKeyDown}
      // The right button that opened it is still ending its click, now over the menu.
      onContextMenu={(event) => event.preventDefault()}
    >
      <Show when={selectedImages().length > 1}>
        <span class="image-menu__count">
          {m.map_images_selected({ count: selectedImages().length })}
        </span>
      </Show>
      <MenuItems gameId={props.gameId} />
    </div>
  );
}

/** They leave out the locked images, except for unlocking, offered when all are locked. */
function MenuItems(props: { gameId: string }) {
  const free = () => unlocked(selectedImages());
  const noneFree = () => free().length === 0;
  const change = (images: SceneImage[], request: Omit<SceneImageChange, "image_id">) => {
    closeImageMenu();
    void editScene(() =>
      updateImages(
        props.gameId,
        images.map((image) => ({ image_id: image.id, ...request })),
      ),
    );
  };
  const toggleLock = () =>
    noneFree() ? change(selectedImages(), { locked: false }) : change(free(), { locked: true });
  return (
    <>
      <button
        type="button"
        role="menuitem"
        class="image-menu__item"
        disabled={noneFree()}
        onClick={() => change(free(), { order: "front" })}
      >
        {m.map_image_front()}
      </button>
      <button
        type="button"
        role="menuitem"
        class="image-menu__item"
        disabled={noneFree()}
        // The top one first, so they keep their own order.
        onClick={() => change(free().reverse(), { order: "back" })}
      >
        {m.map_image_back()}
      </button>
      <button
        type="button"
        role="menuitem"
        class="image-menu__item"
        title={m.map_image_lock_hint()}
        onClick={toggleLock}
      >
        {noneFree() ? m.map_image_unlock() : m.map_image_lock()}
      </button>
      <button
        type="button"
        role="menuitem"
        class="image-menu__item image-menu__item--danger"
        disabled={noneFree()}
        onClick={() => {
          closeImageMenu();
          deleteSelected(props.gameId);
        }}
      >
        {m.map_image_delete()}
        <kbd class="image-menu__key">{m.map_image_delete_shortcut()}</kbd>
      </button>
    </>
  );
}
