// Death saving throws, in the combat container. The label rolls one: the server counts it
// and posts it to the chat. The circles can also be set by hand.

import type { SheetDeathSaves } from "@leiqvtt/client-sdk";
import { For } from "solid-js";
import { m } from "../paraglide/messages.js";
import type { SheetStore } from "./sheetStore";
import { checkName } from "./sheetText";
import "./deathSaves.css";

const CHECK = { type: "death_save" } as const;

export function DeathSavesBox(props: {
  store: SheetStore;
  saves: SheetDeathSaves;
  canEdit: boolean;
}) {
  const Row = (p: { kind: keyof SheetDeathSaves; label: string }) => {
    const count = () => props.saves[p.kind];
    return (
      // biome-ignore lint/a11y/useSemanticElements: subgrid doesn't work on a fieldset.
      <div class="death-saves__row" role="group" aria-label={p.label}>
        <span class="death-saves__name">{p.label}</span>
        <For each={[1, 2, 3]}>
          {(place) => (
            <input
              type="checkbox"
              class={["sheet-bubble death-saves__circle", `death-saves__circle--${p.kind}`]}
              checked={count() >= place}
              disabled={!props.canEdit}
              aria-label={`${p.label}: ${place}`}
              onChange={(event) =>
                // A filled circle empties with those after it.
                void props.store.update({
                  death_saves: { [p.kind]: event.currentTarget.checked ? place : place - 1 },
                })
              }
            />
          )}
        </For>
      </div>
    );
  };

  return (
    <div class="combat-stat death-saves">
      <div class="death-saves__rows">
        <Row kind="successes" label={m.sheet_death_successes()} />
        <Row kind="failures" label={m.sheet_death_failures()} />
      </div>
      <button
        type="button"
        class="sheet-roll combat-stat__label death-saves__roll"
        disabled={!props.canEdit}
        title={props.canEdit ? m.sheet_roll({ check: checkName(CHECK) }) : undefined}
        onClick={() => void props.store.roll(CHECK)}
      >
        {m.sheet_death_saves()}
      </button>
    </div>
  );
}
