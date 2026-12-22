// The floating window frame shared by document windows and sheet editors (docs/TODO.md
// §8): a title bar to move it, a grip to resize it, a close button, and its place
// remembered in this browser.

import type { JSX } from "@solidjs/web";
import { createSignal } from "solid-js";
import { m } from "../paraglide/messages.js";
import { GripIcon } from "./icons";

const MIN_WIDTH = 320;
const MIN_HEIGHT = 220;
const KEY_PREFIX = "leiqvtt.layout.";

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

let cascade = 0;

/** Where a window was last left in this browser, or a new cascaded spot. */
function initialBox(key: string | undefined, size: { w: number; h: number }): Box {
  try {
    const saved =
      key === undefined
        ? null
        : (JSON.parse(localStorage.getItem(KEY_PREFIX + key) ?? "null") as Box | null);
    if (saved && [saved.x, saved.y, saved.w, saved.h].every(Number.isFinite))
      return clampBox(saved);
  } catch {
    // Unreadable: use a default.
  }
  cascade = (cascade + 1) % 6;
  return clampBox({ x: 120 + cascade * 32, y: 80 + cascade * 32, ...size });
}

/** Keeps the title bar reachable inside the window. */
function clampBox(box: Box): Box {
  const w = Math.min(Math.max(box.w, MIN_WIDTH), window.innerWidth);
  const h = Math.min(Math.max(box.h, MIN_HEIGHT), window.innerHeight);
  return {
    w,
    h,
    x: Math.min(Math.max(box.x, 80 - w), window.innerWidth - 80),
    y: Math.min(Math.max(box.y, 0), window.innerHeight - 40),
  };
}

function saveBox(key: string, box: Box): void {
  try {
    localStorage.setItem(KEY_PREFIX + key, JSON.stringify(box));
  } catch {
    // Not fatal: the position just isn't remembered.
  }
}

export function FloatingWindow(props: {
  title: string;
  /** Where its place is remembered (`document.{id}`); none for short-lived windows. */
  storageKey?: string | undefined;
  /** Size when first opened. */
  size?: { w: number; h: number } | undefined;
  z: number;
  class?: string | Record<string, boolean>;
  onFocus: () => void;
  onClose: () => void;
  /** Buttons in the title bar, before the close button. */
  actions?: JSX.Element;
  children: JSX.Element;
}) {
  const [box, setBox] = createSignal<Box>(
    initialBox(props.storageKey, props.size ?? { w: 460, h: 520 }),
  );

  let drag: { x: number; y: number; start: Box; mode: "move" | "resize" } | undefined;
  const startDrag = (event: PointerEvent, mode: "move" | "resize") => {
    if (event.button !== 0) return;
    if (mode === "move" && (event.target as Element).closest("button, a, input, select, textarea"))
      return;
    drag = { x: event.clientX, y: event.clientY, start: box(), mode };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    event.preventDefault();
  };
  const moveDrag = (event: PointerEvent) => {
    if (!drag) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    const start = drag.start;
    setBox(
      clampBox(
        drag.mode === "move"
          ? { ...start, x: start.x + dx, y: start.y + dy }
          : { ...start, w: start.w + dx, h: start.h + dy },
      ),
    );
  };
  const endDrag = () => {
    if (!drag) return;
    drag = undefined;
    if (props.storageKey !== undefined) saveBox(props.storageKey, box());
  };

  return (
    <section
      class={["doc-window", props.class]}
      style={{
        left: `${box().x}px`,
        top: `${box().y}px`,
        width: `${box().w}px`,
        height: `${box().h}px`,
        "z-index": String(props.z),
      }}
      role="dialog"
      aria-label={props.title}
      onPointerDown={() => props.onFocus()}
    >
      <header
        class="doc-window__bar"
        onPointerDown={(event) => startDrag(event, "move")}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <h2 class="doc-window__title">{props.title}</h2>
        <div class="doc-window__actions">
          {props.actions}
          <button
            type="button"
            class="icon-button"
            aria-label={m.dialog_close()}
            title={m.dialog_close()}
            onClick={() => props.onClose()}
          >
            ×
          </button>
        </div>
      </header>

      {props.children}

      <button
        type="button"
        class="doc-window__grip"
        aria-label={m.panel_resize({ panel: props.title })}
        title={m.panel_resize({ panel: props.title })}
        onPointerDown={(event) => startDrag(event, "resize")}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <GripIcon />
      </button>
    </section>
  );
}
