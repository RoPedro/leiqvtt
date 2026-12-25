// The alignment in the sheet's header: a button that opens the nine alignments as a grid,
// chaotic to lawful across and good to evil down. Each end of the two axes has a color
// (styles.css), and a card under the pointer turns into the gradient of its two. A small card
// that follows the mouse explains the alignment under it, here and on the button.

import type { SheetAlignment } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import {
  ALIGNMENTS,
  type Alignment,
  AlignmentSummary,
  alignmentColors,
  alignmentName,
} from "../alignment";
import { CursorCard, createCursorCard } from "../components/CursorCard";
import { ChevronIcon } from "../layout/icons";
import { m } from "../paraglide/messages.js";

/** Row by row, as shown. */
const GRID: readonly Alignment[] = [
  "chaotic_good",
  "neutral_good",
  "lawful_good",
  "chaotic_neutral",
  "neutral",
  "lawful_neutral",
  "chaotic_evil",
  "neutral_evil",
  "lawful_evil",
];

/** Space between the button, the grid and the window's edges, in pixels. */
const GAP = 6;

/** For screen readers, which don't get the card. */
function explained(alignment: Alignment): string {
  return `${ALIGNMENTS[alignment].description()} ${ALIGNMENTS[alignment].example()}`;
}

export function AlignmentPicker(props: {
  alignment: SheetAlignment;
  canEdit: boolean;
  onPick: (alignment: SheetAlignment) => void;
}) {
  const [open, setOpen] = createSignal(false);
  let button: HTMLButtonElement | undefined;
  const chosen = () => (props.alignment === "none" ? undefined : props.alignment);
  const buttonCard = createCursorCard<Alignment>();
  const name = () => alignmentName(props.alignment);

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button?.focus();
  };
  const pick = (alignment: SheetAlignment) => {
    if (alignment !== props.alignment) props.onPick(alignment);
    close(true);
  };

  const Grid = () => {
    let panel: HTMLDivElement | undefined;
    const card = createCursorCard<Alignment>(() => panel);
    onSettled(() => {
      if (!panel || !button) return;
      // In the top layer: the sheet's window scrolls and would cut the grid off.
      panel.showPopover?.();
      const anchor = button.getBoundingClientRect();
      const { width, height } = panel.getBoundingClientRect();
      const left = anchor.left + (anchor.width - width) / 2;
      const below = anchor.bottom + GAP;
      const top = below + height > window.innerHeight - GAP ? anchor.top - GAP - height : below;
      panel.style.left = `${Math.max(GAP, Math.min(left, window.innerWidth - width - GAP))}px`;
      panel.style.top = `${Math.max(GAP, top)}px`;
      const first = panel.querySelector<HTMLElement>('[aria-pressed="true"]');
      (first ?? panel.querySelector("button"))?.focus({ preventScroll: true });

      const leave = (event: Event) => {
        const target = event.target as Node;
        if (!panel?.contains(target) && !button?.contains(target)) close(false);
      };
      // It doesn't follow the button, so it closes when that moves.
      const moved = () => close(false);
      document.addEventListener("pointerdown", leave, true);
      document.addEventListener("focusin", leave);
      window.addEventListener("scroll", moved, true);
      window.addEventListener("resize", moved);
      return () => {
        document.removeEventListener("pointerdown", leave, true);
        document.removeEventListener("focusin", leave);
        window.removeEventListener("scroll", moved, true);
        window.removeEventListener("resize", moved);
      };
    });
    return (
      <div
        class="alignment-picker__panel"
        popover="manual"
        role="dialog"
        aria-label={m.sheet_alignment()}
        ref={(element: HTMLDivElement) => {
          panel = element;
        }}
      >
        <div class="alignment-picker__grid">
          <For each={GRID}>
            {(alignment) => (
              <button
                type="button"
                class={`alignment-card ${alignmentColors(alignment)}`}
                aria-pressed={alignment === props.alignment ? "true" : "false"}
                aria-description={explained(alignment)}
                ref={card.over(() => alignment)}
                onClick={() => pick(alignment)}
              >
                <span>{alignmentName(alignment)}</span>
              </button>
            )}
          </For>
        </div>
        <Show when={chosen()}>
          <button type="button" class="link-button" onClick={() => pick("none")}>
            {m.sheet_alignment_clear()}
          </button>
        </Show>
        <CursorCard card={card}>
          {(alignment) => <AlignmentSummary alignment={alignment()} />}
        </CursorCard>
      </div>
    );
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only catches Escape from the buttons inside
    <div
      class="classic-sheet__class"
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !open()) return;
        event.stopPropagation();
        close(true);
      }}
    >
      <span>{m.sheet_alignment()}</span>
      {/* Around the button, because a viewer's is disabled and gets no mouse events. The open
          grid has cards of its own. */}
      <div
        class="alignment-picker__field"
        ref={buttonCard.over(() => (open() ? undefined : chosen()))}
      >
        <button
          type="button"
          class="settings__select classic-sheet__class-choice alignment-picker__button"
          aria-haspopup="dialog"
          aria-expanded={open() ? "true" : "false"}
          aria-label={m.sheet_alignment_current({ alignment: name() })}
          aria-description={chosen() && explained(chosen() as Alignment)}
          disabled={!props.canEdit}
          ref={(element: HTMLButtonElement) => {
            button = element;
          }}
          onClick={() => setOpen(!open())}
        >
          <Show when={chosen()}>
            <span
              class={`alignment-picker__swatch ${alignmentColors(props.alignment)}`}
              aria-hidden="true"
            />
          </Show>
          <span class="alignment-picker__name">{name()}</span>
          <ChevronIcon direction="down" />
        </button>
      </div>
      <CursorCard card={buttonCard}>
        {(alignment) => <AlignmentSummary alignment={alignment()} />}
      </CursorCard>
      <Show when={open()}>
        <Grid />
      </Show>
    </div>
  );
}
