// The race and subrace in the sheet's header, from what this user's compendium shows.
// Picking one ticks its skills and fills the proficiencies (docs/CLASS_SHEETS.md §6.9).

import type { CompendiumRace } from "@leiqvtt/client-sdk";
import { createEffect, createSignal, Show } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { m } from "../paraglide/messages.js";
import { ChoiceField, withCurrent } from "./ClassPicker";
import type { FeatureStore } from "./featureStore";

export function RacePicker(props: { features: FeatureStore; canEdit: boolean }) {
  const [races, setRaces] = createSignal<CompendiumRace[]>([]);
  const list = () => props.features.list();
  const gameId = props.features.gameId;

  createEffect(
    () => (props.canEdit ? { all: allEditionsChoice() } : undefined),
    (query) => {
      if (!query) return;
      let current = true;
      api
        .compendiumRaces(gameId, query.all)
        .then((found) => {
          if (current) setRaces(found.races);
        })
        .catch(() => {
          if (current) setRaces([]);
        });
      return () => {
        current = false;
      };
    },
  );

  const subraces = () =>
    withCurrent(
      races().find((race) => race.key === list()?.race?.key)?.subraces ?? [],
      list()?.subrace,
    );

  return (
    <>
      <ChoiceField
        label={m.sheet_race()}
        choices={withCurrent(races(), list()?.race)}
        current={list()?.race?.key}
        disabled={!props.canEdit}
        onPick={(key) => void props.features.setRace(key)}
      />
      {/* Many races have no subraces: then there's nothing to choose. */}
      <Show when={list()?.race && subraces().length > 0}>
        <ChoiceField
          label={m.sheet_subrace()}
          choices={subraces()}
          current={list()?.subrace?.key}
          disabled={!props.canEdit}
          onPick={(key) => void props.features.setRace(list()?.race?.key, key)}
        />
      </Show>
    </>
  );
}
