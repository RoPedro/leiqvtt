// A small card that follows the mouse while it's over something, for explanations. With the
// keyboard it opens beside what has the focus. What it shows is up to the caller:
//
//   const card = createCursorCard<Thing>();
//   <button ref={card.over(() => thing)}>…</button>
//   <CursorCard card={card}>{(thing) => <About thing={thing()} />}</CursorCard>
//
// Screen readers don't get the card: give the element an `aria-description` too.

import type { JSX } from "@solidjs/web";
import { type Accessor, createEffect, createSignal, Show } from "solid-js";

/** Space between the mouse and the card, and the least to the window's edges, in pixels. */
const OFFSET = 16;
const EDGE = 6;

interface Target<T> {
  value: () => T | undefined;
}

export interface CursorCardControl<T> {
  /** Makes an element show the card. While `value` gives nothing, there's no card. */
  over: (value: () => T | undefined) => (element: HTMLElement) => void;
  /** What the card is about now. */
  value: Accessor<T | undefined>;
  attach: (card: HTMLElement) => void;
  place: () => void;
}

/** `beside`: what the keyboard's card opens beside, when the focused element's neighbors
 *  would end up under it. */
export function createCursorCard<T>(beside?: () => HTMLElement | undefined): CursorCardControl<T> {
  const [target, setTarget] = createSignal<Target<T> | undefined>(undefined);
  let card: HTMLElement | undefined;
  /** Where the card goes next to: the mouse, or the box of the focused element. */
  let near = { left: 0, right: 0, top: 0, bottom: 0 };

  // Straight to the element: the mouse moves far more often than the content changes.
  const place = () => {
    if (!card) return;
    const { offsetWidth: width, offsetHeight: height } = card;
    const right = near.right + OFFSET;
    const left = right + width > window.innerWidth - EDGE ? near.left - OFFSET - width : right;
    const top = Math.min(near.bottom + OFFSET, window.innerHeight - EDGE - height);
    card.style.left = `${Math.max(EDGE, left)}px`;
    card.style.top = `${Math.max(EDGE, top)}px`;
  };

  return {
    value: () => target()?.value(),
    place,
    attach: (element) => {
      card = element;
    },
    over: (value) => (element) => {
      const mine: Target<T> = { value };
      const follow = (event: PointerEvent) => {
        // A finger has no hover: the card would only flash under it.
        if (event.pointerType === "touch") return;
        near = {
          left: event.clientX,
          right: event.clientX,
          top: event.clientY,
          bottom: event.clientY,
        };
        setTarget(mine);
        place();
      };
      // Leaving one element for the next can report the new one first.
      const leave = () => setTarget((current) => (current === mine ? undefined : current));
      element.addEventListener("pointerenter", follow);
      element.addEventListener("pointermove", follow);
      element.addEventListener("pointerleave", leave);
      element.addEventListener("focusin", (event) => {
        if (!(event.target as Element).matches(":focus-visible")) return;
        const { left, right, top } = (beside?.() ?? element).getBoundingClientRect();
        near = { left, right, top, bottom: top - OFFSET };
        setTarget(mine);
      });
      element.addEventListener("focusout", leave);
    },
  };
}

export function CursorCard<T>(props: {
  card: CursorCardControl<T>;
  children: (value: Accessor<T>) => JSX.Element;
}) {
  const Card = (p: { value: Accessor<T> }) => {
    let element: HTMLDivElement | undefined;
    createEffect(
      () => p.value(),
      () => {
        if (!element) return;
        props.card.attach(element);
        // In the top layer, so no window or panel cuts it off.
        if (!element.matches(":popover-open")) element.showPopover();
        props.card.place();
      },
    );
    return (
      <div
        class="cursor-card"
        popover="manual"
        aria-hidden="true"
        ref={(created: HTMLDivElement) => {
          element = created;
        }}
      >
        {props.children(p.value)}
      </div>
    );
  };
  return (
    <Show when={props.card.value()}>
      {(value) => <Card value={value as unknown as Accessor<T>} />}
    </Show>
  );
}
