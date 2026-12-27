// The background in the sheet's header, from what this user's compendium shows. Picking
// one ticks its skills and fills the proficiencies, like the race's (docs/CLASS_SHEETS.md
// §6.11).

import type { CompendiumEntrySummary } from "@leiqvtt/client-sdk";
import { createEffect, createSignal } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { m } from "../paraglide/messages.js";
import { ChoiceField, withCurrent } from "./ClassPicker";
import type { FeatureStore } from "./featureStore";

const PAGE = 100;

/** Every background; there can be more than one page of them. */
async function allBackgrounds(
  gameId: string,
  allEditions: boolean,
): Promise<CompendiumEntrySummary[]> {
  const found: CompendiumEntrySummary[] = [];
  for (;;) {
    const page = await api.compendiumSearch(gameId, {
      kinds: ["background"],
      allEditions,
      byBook: true,
      offset: found.length,
      limit: PAGE,
    });
    found.push(...page.entries);
    if (!page.more || page.entries.length === 0) return found;
  }
}

export function BackgroundPicker(props: { features: FeatureStore; canEdit: boolean }) {
  const [backgrounds, setBackgrounds] = createSignal<CompendiumEntrySummary[]>([]);
  const current = () => props.features.list()?.background;
  const gameId = props.features.gameId;

  createEffect(
    () => (props.canEdit ? { all: allEditionsChoice() } : undefined),
    (query) => {
      if (!query) return;
      let latest = true;
      allBackgrounds(gameId, query.all)
        .then((found) => {
          if (latest) setBackgrounds(found);
        })
        .catch(() => {
          if (latest) setBackgrounds([]);
        });
      return () => {
        latest = false;
      };
    },
  );

  return (
    <ChoiceField
      label={m.sheet_background()}
      none={m.sheet_background_none()}
      choices={withCurrent(backgrounds(), current())}
      current={current()?.key}
      disabled={!props.canEdit}
      onPick={(key) => void props.features.setBackground(key)}
    />
  );
}
