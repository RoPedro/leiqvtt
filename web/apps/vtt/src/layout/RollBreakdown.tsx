import type { RollResult, RollVisibility } from "@leiqvtt/client-sdk";
import { For, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { getLocale } from "../paraglide/runtime.js";
import { checkName } from "../sheet/sheetText";

export function formatSigned(value: number): string {
  return new Intl.NumberFormat(getLocale(), { signDisplay: "exceptZero" }).format(value);
}

/** "3d6", or "3d6 +2 each" (the modifier is added to every die). */
export function rollFormula(count: number, sides: number, modifier: number): string {
  const dice = `${count}d${sides}`;
  return modifier === 0 ? dice : m.dice_formula_each({ dice, modifier: formatSigned(modifier) });
}

/** "Ana rolled 2d6", or for a sheet roll "Ana rolled Athletics (Thorin)". */
export function rolledText(name: string, roll: RollResult): string {
  const label = roll.label;
  if (label) {
    return m.chat_rolled_check({ name, check: checkName(label.check), sheet: label.sheet_name });
  }
  return m.chat_rolled({ name, formula: rollFormula(roll.count, roll.sides, roll.modifier) });
}

export function visibilityLabel(visibility: RollVisibility): string {
  switch (visibility) {
    case "gm":
      return m.dice_visibility_gm();
    case "self":
      return m.dice_visibility_self();
    default:
      return m.dice_visibility_public();
  }
}

/**
 * A roll as each die plus its modifier, then the total: (4 + 2) + (6 + 2) = 14.
 * Used by the dice panel and by roll entries in the chat. `compact` shrinks the total.
 */
export function RollBreakdown(props: { roll: RollResult; compact?: boolean }) {
  return (
    <div class={["dice-result__line", { "dice-result__line--compact": props.compact === true }]}>
      <For each={props.roll.dice}>
        {(die, index) => (
          <>
            <Show when={index() > 0}>
              <span class="dice-result__op" aria-hidden="true">
                +
              </span>
            </Show>
            <span
              class={[
                "dice-result__die",
                {
                  "dice-result__die--max": die === props.roll.sides,
                  "dice-result__die--min": die === 1,
                },
              ]}
            >
              {die}
              <Show when={props.roll.modifier !== 0}>
                <span class="dice-result__mod">
                  {" "}
                  {props.roll.modifier > 0 ? "+" : "−"} {Math.abs(props.roll.modifier)}
                </span>
              </Show>
            </span>
          </>
        )}
      </For>
      <span class="dice-result__op" aria-hidden="true">
        =
      </span>
      <span class="visually-hidden">{m.dice_results_total({ total: props.roll.total })}</span>
      <span class="dice-result__total" aria-hidden="true">
        {props.roll.total}
      </span>
    </div>
  );
}
