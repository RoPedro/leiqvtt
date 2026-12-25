// A whole compendium entry as text: the compendium tab, sheet features and shared
// features in the chat all show entries through this.

import type { CompendiumEntry } from "@leiqvtt/client-sdk";
import { For, Match, Show, Switch } from "solid-js";
import { ClassView, SubclassView } from "./compendiumClass";
import { GroupItems, ItemFacts } from "./compendiumItem";
import { EntryBlock, type EntryLink, IncludedContext } from "./compendiumText";
import { m } from "./paraglide/messages.js";

/** Kinds shown as items: single items, groups of them, and generic magic items. */
const ITEM_KINDS = ["item", "item_group", "magic_variant"];

/** The entry's text, laid out for its kind. */
export function EntryBody(props: { entry: CompendiumEntry; onLink: (link: EntryLink) => void }) {
  return (
    <IncludedContext value={findIncluded(props.entry)}>
      <div class="entry-text">
        <Switch fallback={<EntrySections data={props.entry.data} onLink={props.onLink} />}>
          <Match when={props.entry.kind === "class"}>
            <ClassView entry={props.entry} find={findIncluded(props.entry)} onLink={props.onLink} />
          </Match>
          <Match when={ITEM_KINDS.includes(props.entry.kind)}>
            <ItemFacts data={props.entry.data} onLink={props.onLink} />
            <EntrySections data={props.entry.data} onLink={props.onLink} />
            <GroupItems data={props.entry.data} onLink={props.onLink} />
          </Match>
          <Match when={props.entry.kind === "subclass"}>
            <SubclassView
              entry={props.entry}
              find={findIncluded(props.entry)}
              onLink={props.onLink}
            />
          </Match>
        </Switch>
      </div>
    </IncludedContext>
  );
}

/** Looks up the entries the server sent along with `entry` (its features). */
export function findIncluded(
  entry: CompendiumEntry,
): (link: EntryLink) => CompendiumEntry | undefined {
  const byKey = new Map(
    (entry.included ?? []).map((e) => [`${e.kind}\u0000${e.key.toLowerCase()}`, e] as const),
  );
  return (link) => byKey.get(`${link.kind}\u0000${link.key.toLowerCase()}`);
}

/** The parts of an entry that hold text, in reading order. */
const TEXT_SECTIONS: readonly (readonly [string, () => string])[] = [
  ["entries", () => ""],
  ["entriesHigherLevel", () => ""],
  ["trait", () => m.compendium_section_traits()],
  ["spellcasting", () => m.compendium_section_spellcasting()],
  ["action", () => m.compendium_section_actions()],
  ["bonus", () => m.compendium_section_bonus()],
  ["reaction", () => m.compendium_section_reactions()],
  ["legendary", () => m.compendium_section_legendary()],
  ["additionalEntries", () => ""],
];

export function EntrySections(props: {
  data: Record<string, unknown>;
  onLink: (link: EntryLink) => void;
}) {
  return (
    <>
      <Show when={Array.isArray(props.data.rows) && !props.data.entries}>
        <EntryBlock entry={{ type: "table", ...props.data }} onLink={props.onLink} />
      </Show>
      <For each={TEXT_SECTIONS.filter(([field]) => Array.isArray(props.data[field]))}>
        {([field, title]) => (
          <section>
            <Show when={title()}>
              <h4 class="compendium__section">{title()}</h4>
            </Show>
            <For each={props.data[field] as unknown[]}>
              {(entry) => <EntryBlock entry={entry} onLink={props.onLink} depth={1} />}
            </For>
          </section>
        )}
      </For>
    </>
  );
}
