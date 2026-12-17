import type { JSX } from "@solidjs/web";
import { createSignal } from "solid-js";
import { m } from "../paraglide/messages.js";
import { ariaBool } from "./aria";
import { ChevronIcon, GripIcon } from "./icons";
import { clamp, loadBoolean, loadNumber, save } from "./persist";

const MIN_SCALE = 0.7;
const MAX_SCALE = 1.6;
const KEY_STEP = 0.05;

/** Collapsed height: the header (fixed in CSS by --panel-header-height) plus borders. */
const COLLAPSED_HEIGHT = "calc(var(--panel-header-height) + 2px)";

interface FloatingPanelProps {
  /** Stable id, used for saving the panel's size and collapsed state. */
  id: string;
  title: string;
  /** Size at scale 1, in CSS pixels. Resizing keeps this aspect ratio. */
  baseWidth: number;
  baseHeight: number;
  /**
   * Corner of the resize grip. Use "top-right" for panels anchored to the bottom of the
   * screen, so they grow upwards. Defaults to "bottom-right".
   */
  grip?: "bottom-right" | "top-right";
  children: JSX.Element;
}

/**
 * A panel floating over the canvas. It can be collapsed to its header and resized from a
 * corner grip; resizing keeps its proportions (docs/TODO.md §4).
 */
export function FloatingPanel(props: FloatingPanelProps) {
  const [collapsed, setCollapsed] = createSignal(loadBoolean(`${props.id}.collapsed`, false));
  const [scale, setScale] = createSignal(loadNumber(`${props.id}.scale`, 1, MIN_SCALE, MAX_SCALE));
  const [resizing, setResizing] = createSignal(false);

  const gripOnTop = () => props.grip === "top-right";

  let drag: { x: number; y: number; scale: number } | undefined;
  let current = 1;

  const applyScale = (next: number) => {
    current = clamp(next, MIN_SCALE, MAX_SCALE);
    setScale(current);
  };

  const onPointerDown = (event: PointerEvent) => {
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    current = scale();
    drag = { x: event.clientX, y: event.clientY, scale: current };
    setResizing(true);
  };

  const onPointerMove = (event: PointerEvent) => {
    if (!drag) return;
    // A top grip grows the panel when dragged up; a bottom grip when dragged down.
    const dy = gripOnTop() ? drag.y - event.clientY : event.clientY - drag.y;
    const byWidth = drag.scale + (event.clientX - drag.x) / props.baseWidth;
    const byHeight = drag.scale + dy / props.baseHeight;
    // Follow whichever axis the pointer moved further along, keeping the aspect ratio.
    applyScale(
      Math.abs(byWidth - drag.scale) > Math.abs(byHeight - drag.scale) ? byWidth : byHeight,
    );
  };

  const onPointerUp = () => {
    if (!drag) return;
    drag = undefined;
    setResizing(false);
    save(`${props.id}.scale`, current);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const grow = gripOnTop() ? "ArrowUp" : "ArrowDown";
    const shrink = gripOnTop() ? "ArrowDown" : "ArrowUp";
    const delta =
      event.key === "ArrowRight" || event.key === grow
        ? KEY_STEP
        : event.key === "ArrowLeft" || event.key === shrink
          ? -KEY_STEP
          : undefined;
    if (delta === undefined) return;
    event.preventDefault();
    applyScale(scale() + delta);
    save(`${props.id}.scale`, current);
  };

  const toggle = () => {
    const next = !collapsed();
    setCollapsed(next);
    save(`${props.id}.collapsed`, next);
  };

  const toggleLabel = () =>
    collapsed() ? m.panel_expand({ panel: props.title }) : m.panel_collapse({ panel: props.title });

  return (
    <section
      class={{
        "floating-panel": true,
        "floating-panel--collapsed": collapsed(),
        "floating-panel--grip-top": gripOnTop(),
        "floating-panel--resizing": resizing(),
      }}
      style={{
        width: `${props.baseWidth * scale()}px`,
        // Explicit heights in both states so the change can be animated in CSS.
        height: collapsed() ? COLLAPSED_HEIGHT : `${props.baseHeight * scale()}px`,
      }}
      aria-label={props.title}
    >
      <header class="floating-panel__header">
        <h2 class="floating-panel__title">{props.title}</h2>
        <button
          type="button"
          class="icon-button floating-panel__toggle"
          aria-expanded={ariaBool(!collapsed())}
          aria-label={toggleLabel()}
          title={toggleLabel()}
          onClick={toggle}
        >
          <ChevronIcon direction={collapsed() ? "down" : "up"} />
        </button>
      </header>

      {/* Stays mounted while collapsed so the collapse can animate; `inert` hides it from
          focus and assistive technology. */}
      <div class="floating-panel__body" inert={collapsed()}>
        {props.children}
      </div>

      <button
        type="button"
        class="floating-panel__grip"
        aria-label={m.panel_resize({ panel: props.title })}
        title={m.panel_resize({ panel: props.title })}
        tabindex={collapsed() ? -1 : 0}
        aria-hidden={collapsed() ? "true" : undefined}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onKeyDown={onKeyDown}
      >
        <GripIcon />
      </button>
    </section>
  );
}
