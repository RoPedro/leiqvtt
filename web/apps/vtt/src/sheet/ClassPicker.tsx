// The class and subclass in the sheet's header, picked from what this user's compendium
// shows. Picking a class fills the features column (docs/CLASS_SHEETS.md §6.6).

import type { CompendiumEntrySummary, SheetClassInfo } from "@leiqvtt/client-sdk";
import { createEffect, createSignal, For } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { m } from "../paraglide/messages.js";
import type { FeatureStore } from "./featureStore";

const CLASSES_MAX = 100;

export interface Choice {
  key: string;
  name: string;
  source: string;
}

/** The choices, plus the current one when the compendium no longer lists it. */
export function withCurrent(list: Choice[], current: SheetClassInfo | undefined): Choice[] {
  return current && !list.some((each) => each.key === current.key) ? [current, ...list] : list;
}

/** One labelled choice in the sheet's header, each option with its source. */
export function ChoiceField(props: {
  label: string;
  choices: Choice[];
  current: string | undefined;
  disabled: boolean;
  title?: string | undefined;
  /** The option for not choosing; "None" unless given. */
  none?: string;
  /** Says why there's nothing to choose. The field then stays in its place, greyed out. */
  empty?: string | undefined;
  onPick: (key: string | undefined) => void;
}) {
  return (
    <label class="classic-sheet__class" title={props.title}>
      <span>{props.label}</span>
      <select
        class={[
          "settings__select classic-sheet__class-choice",
          { "classic-sheet__class-choice--empty": props.empty !== undefined },
        ]}
        disabled={props.disabled || props.empty !== undefined}
        onChange={(event) => props.onPick(event.currentTarget.value || undefined)}
      >
        <option value="" selected={props.current === undefined}>
          {props.empty ?? props.none ?? m.sheet_class_none()}
        </option>
        <For each={props.choices}>
          {(choice) => (
            <option value={choice.key} selected={choice.key === props.current}>
              {m.sheet_class_option({ name: choice.name, source: choice.source })}
            </option>
          )}
        </For>
      </select>
    </label>
  );
}

export function ClassPicker(props: { features: FeatureStore; canEdit: boolean; level: number }) {
  const [classes, setClasses] = createSignal<CompendiumEntrySummary[]>([]);
  const [subclasses, setSubclasses] = createSignal<CompendiumEntrySummary[] | undefined>();
  const list = () => props.features.list();
  const gameId = props.features.gameId;

  createEffect(
    () => (props.canEdit ? { all: allEditionsChoice() } : undefined),
    (query) => {
      if (!query) return;
      api
        .compendiumSearch(gameId, {
          kinds: ["class"],
          allEditions: query.all,
          byBook: true,
          limit: CLASSES_MAX,
        })
        .then((page) => setClasses(page.entries))
        .catch(() => setClasses([]));
    },
  );
  createEffect(
    () => ({ key: props.canEdit ? list()?.class?.key : undefined, all: allEditionsChoice() }),
    ({ key, all }) => {
      let current = true;
      setSubclasses(undefined);
      if (key) {
        api
          .compendiumEntry(gameId, "class", key, all)
          .then((entry) => {
            if (current) setSubclasses(entry.subclasses ?? []);
          })
          .catch(() => {
            if (current) setSubclasses([]);
          });
      }
      return () => {
        current = false;
      };
    },
  );

  /** Too early to choose one: the class picks it at a later level. */
  const tooEarly = () => props.level < (list()?.subclass_level ?? 1) && !list()?.subclass;
  /** No class yet, too early, or a class without any. Not said while they load. */
  const noSubclass = () =>
    !list()?.class || tooEarly() || (subclasses()?.length === 0 && !list()?.subclass);

  return (
    <>
      <ChoiceField
        label={m.sheet_class()}
        choices={withCurrent(classes(), list()?.class)}
        current={list()?.class?.key}
        disabled={!props.canEdit}
        onPick={(key) => void props.features.setClass(key)}
      />
      <ChoiceField
        label={m.sheet_subclass()}
        choices={withCurrent(subclasses() ?? [], list()?.subclass)}
        current={list()?.subclass?.key}
        disabled={!props.canEdit}
        empty={noSubclass() ? m.sheet_subclass_empty() : undefined}
        title={
          list()?.class && tooEarly()
            ? m.sheet_subclass_at({ level: list()?.subclass_level ?? 1 })
            : undefined
        }
        onPick={(key) => void props.features.setClass(list()?.class?.key, key)}
      />
    </>
  );
}
