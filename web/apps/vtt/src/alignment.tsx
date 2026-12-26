// The nine alignments: names, short descriptions with an example, and colors. The texts are
// ours, written in the manner of the Player's Handbooks (docs/CLASS_SHEETS.md §6.11).
// Nothing here depends on the sheet.

import type { SheetAlignment } from "@leiqvtt/client-sdk";
import { Show } from "solid-js";
import { m } from "./paraglide/messages.js";

/** One of the nine; a sheet's alignment can also be "none". */
export type Alignment = Exclude<SheetAlignment, "none">;

interface AlignmentTexts {
  name: () => string;
  /** One sentence on how creatures of this alignment behave. */
  description: () => string;
  /** One sentence with someone who probably has it. */
  example: () => string;
}

export const ALIGNMENTS: Record<Alignment, AlignmentTexts> = {
  lawful_good: {
    name: () => m.alignment_lawful_good(),
    description: () => m.alignment_lawful_good_description(),
    example: () => m.alignment_lawful_good_example(),
  },
  neutral_good: {
    name: () => m.alignment_neutral_good(),
    description: () => m.alignment_neutral_good_description(),
    example: () => m.alignment_neutral_good_example(),
  },
  chaotic_good: {
    name: () => m.alignment_chaotic_good(),
    description: () => m.alignment_chaotic_good_description(),
    example: () => m.alignment_chaotic_good_example(),
  },
  lawful_neutral: {
    name: () => m.alignment_lawful_neutral(),
    description: () => m.alignment_lawful_neutral_description(),
    example: () => m.alignment_lawful_neutral_example(),
  },
  neutral: {
    name: () => m.alignment_neutral(),
    description: () => m.alignment_neutral_description(),
    example: () => m.alignment_neutral_example(),
  },
  chaotic_neutral: {
    name: () => m.alignment_chaotic_neutral(),
    description: () => m.alignment_chaotic_neutral_description(),
    example: () => m.alignment_chaotic_neutral_example(),
  },
  lawful_evil: {
    name: () => m.alignment_lawful_evil(),
    description: () => m.alignment_lawful_evil_description(),
    example: () => m.alignment_lawful_evil_example(),
  },
  neutral_evil: {
    name: () => m.alignment_neutral_evil(),
    description: () => m.alignment_neutral_evil_description(),
    example: () => m.alignment_neutral_evil_example(),
  },
  chaotic_evil: {
    name: () => m.alignment_chaotic_evil(),
    description: () => m.alignment_chaotic_evil_description(),
    example: () => m.alignment_chaotic_evil_example(),
  },
};

/** The alignment's name, or "None". */
export function alignmentName(alignment: SheetAlignment): string {
  return alignment === "none" ? m.alignment_none() : ALIGNMENTS[alignment].name();
}

/** The classes that set an alignment's two colors as CSS variables (styles.css):
 *  `chaotic_good` → chaotic across, good down. */
export function alignmentColors(alignment: SheetAlignment): string {
  const [across = "neutral", down = across] = alignment.split("_");
  return `alignment-colors alignment-colors--x-${across} alignment-colors--y-${down}`;
}

/** An alignment's name, description and example, to put in any card or window. */
export function AlignmentSummary(props: { alignment: SheetAlignment }) {
  const texts = () => (props.alignment === "none" ? undefined : ALIGNMENTS[props.alignment]);
  return (
    <Show when={texts()}>
      {(current) => (
        <div class={`alignment-summary ${alignmentColors(props.alignment)}`}>
          <strong class="alignment-summary__name">{current().name()}</strong>
          <p>{current().description()}</p>
          <p class="alignment-summary__example">{current().example()}</p>
        </div>
      )}
    </Show>
  );
}
