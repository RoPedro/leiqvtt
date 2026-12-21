import type { ClassLevel, CompendiumEntry, CompendiumEntrySummary } from "@leiqvtt/client-sdk";
import { ApiRequestError } from "@leiqvtt/client-sdk";
import { createEffect, createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { ClassView, SubclassView } from "../compendiumClass";
import { ItemFacts } from "../compendiumItem";
import { EntryBlock, type EntryLink, IncludedContext } from "../compendiumText";
import { findGame } from "../games";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";

const PAGE = 50;
const SEARCH_DELAY_MS = 250;

/** Kind filters, each a group of the server's kind codes. */
export const KIND_GROUPS = [
  { id: "all", kinds: [] as string[], label: () => m.compendium_kind_all() },
  { id: "spells", kinds: ["spell"], label: () => m.compendium_kind_spells() },
  {
    id: "items",
    kinds: ["item", "magic_variant", "item_group"],
    label: () => m.compendium_kind_items(),
  },
  {
    id: "monsters",
    kinds: ["monster", "legendary_group"],
    label: () => m.compendium_kind_monsters(),
  },
  {
    id: "classes",
    kinds: ["class", "subclass", "class_feature", "subclass_feature", "optional_feature"],
    label: () => m.compendium_kind_classes(),
  },
  { id: "races", kinds: ["race"], label: () => m.compendium_kind_races() },
  { id: "backgrounds", kinds: ["background"], label: () => m.compendium_kind_backgrounds() },
  { id: "feats", kinds: ["feat"], label: () => m.compendium_kind_feats() },
  {
    id: "conditions",
    kinds: ["condition", "disease", "status"],
    label: () => m.compendium_kind_conditions(),
  },
  {
    id: "rules",
    kinds: [
      "action",
      "skill",
      "sense",
      "variant_rule",
      "item_property",
      "item_mastery",
      "language",
      "table",
    ],
    label: () => m.compendium_kind_rules(),
  },
] as const;

type GroupId = (typeof KIND_GROUPS)[number]["id"];

/** The filter label for an entry's kind, shown next to its name. */
export function kindLabel(kind: string): string {
  const group = KIND_GROUPS.find(
    (g) => g.id !== "all" && (g.kinds as readonly string[]).includes(kind),
  );
  return group ? group.label() : kind;
}

/** Compendium tab: search the game's compendium and read entries. */
export function CompendiumTab(props: { gameId?: string | undefined; role: Role }) {
  const game = () => (props.gameId ? findGame(props.gameId) : undefined);
  const [text, setText] = createSignal("");
  const [group, setGroup] = createSignal<GroupId>("all");
  const [results, setResults] = createSignal<CompendiumEntrySummary[]>([]);
  const [more, setMore] = createSignal(false);
  const [loading, setLoading] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  /** Entries opened, newest last: links push, "Back" pops. */
  const [opened, setOpened] = createSignal<CompendiumEntry[]>([]);
  const [openFailed, setOpenFailed] = createSignal<string | undefined>();

  const groups = createMemo(() =>
    KIND_GROUPS.filter(
      (g) => g.id !== "monsters" || props.role === "gm" || game()?.players_can_see_monsters,
    ),
  );

  let request = 0;
  /** What the list depends on: when any of it changes, it reloads from the start. */
  const listQuery = createMemo(() => ({
    gameId: props.gameId,
    q: text().trim(),
    kinds: [...(KIND_GROUPS.find((g) => g.id === group())?.kinds ?? [])],
    allEditions: allEditionsChoice(),
    // Settings the GM changes live also change what's listed.
    settings: JSON.stringify([
      game()?.rules_edition,
      game()?.compendium_all_editions,
      game()?.compendium_show_playtest,
      game()?.compendium_show_universes_beyond,
      game()?.players_can_see_monsters,
    ]),
  }));

  const load = async (offset: number) => {
    const query = listQuery();
    if (!query.gameId) return;
    const mine = ++request;
    setLoading(true);
    setFailed(false);
    try {
      const page = await api.compendiumSearch(query.gameId, {
        q: query.q,
        kinds: query.kinds,
        allEditions: query.allEditions,
        offset,
        limit: PAGE,
      });
      if (mine !== request) return;
      setResults(offset === 0 ? page.entries : [...results(), ...page.entries]);
      setMore(page.more);
    } catch {
      if (mine === request) setFailed(true);
    } finally {
      if (mine === request) setLoading(false);
    }
  };

  createEffect(
    () => listQuery(),
    (query) => {
      const timer = setTimeout(() => void load(0), query.q ? SEARCH_DELAY_MS : 0);
      return () => clearTimeout(timer);
    },
  );

  const open = async (link: EntryLink) => {
    const gameId = props.gameId;
    if (!gameId) return;
    setOpenFailed(undefined);
    try {
      const entry = await api.compendiumEntry(gameId, link.kind, link.key, allEditionsChoice());
      setOpened([...opened(), entry]);
    } catch (e) {
      setOpenFailed(
        e instanceof ApiRequestError && e.code === "compendium_entry_not_found"
          ? m.compendium_entry_not_found()
          : m.compendium_load_error(),
      );
    }
  };

  const current = () => opened().at(-1);

  return (
    <div class="compendium">
      <h2 class="sidebar__heading">{m.tab_compendium()}</h2>
      <Show
        when={current()}
        fallback={
          <>
            <div class="compendium__filters">
              <input
                type="search"
                class="compendium__search"
                placeholder={m.compendium_search_placeholder()}
                aria-label={m.compendium_search_placeholder()}
                value={text()}
                onInput={(event) => setText(event.currentTarget.value)}
              />
              <select
                class="settings__select"
                aria-label={m.compendium_kind_label()}
                value={group()}
                onChange={(event) => setGroup(event.currentTarget.value as GroupId)}
              >
                <For each={groups()}>{(g) => <option value={g.id}>{g.label()}</option>}</For>
              </select>
            </div>
            <Show when={openFailed()}>
              {(message) => (
                <p class="form-error" role="alert">
                  {message()}
                </p>
              )}
            </Show>
            <Show when={failed()}>
              <p class="form-error" role="alert">
                {m.compendium_load_error()}
              </p>
            </Show>
            <Show when={!loading() && !failed() && results().length === 0}>
              <p class="muted">{m.compendium_empty()}</p>
            </Show>
            <ul class="compendium__results">
              <For each={results()} keyed={(entry) => `${entry.kind}:${entry.key}`}>
                {(entry) => (
                  <li>
                    <button
                      type="button"
                      class="compendium__result"
                      onClick={() => void open({ kind: entry().kind, key: entry().key })}
                    >
                      <span class="compendium__result-name">{entry().name}</span>
                      <span class="compendium__result-meta">
                        {kindLabel(entry().kind)} · {entry().source}
                        <Show when={entry().level}>
                          {(level) => <> · {m.compendium_class_level_n({ level: level() })}</>}
                        </Show>
                      </span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
            <Show when={more()}>
              <button
                type="button"
                class="link-button"
                disabled={loading()}
                onClick={() => void load(results().length)}
              >
                {m.compendium_load_more()}
              </button>
            </Show>
          </>
        }
      >
        {(entry) => (
          <article class="compendium__entry" aria-labelledby="compendium-entry-title">
            <button
              type="button"
              class="link-button"
              onClick={() => {
                setOpenFailed(undefined);
                setOpened(opened().slice(0, -1));
              }}
            >
              ← {m.compendium_back()}
            </button>
            <h3 id="compendium-entry-title" class="compendium__entry-title">
              {entry().name}
            </h3>
            <p class="compendium__result-meta">
              {kindLabel(entry().kind)} · {entry().source_name}
              <Show when={entry().page}>
                {(page) => <> · {m.compendium_page({ page: page() })}</>}
              </Show>
            </p>

            <Show when={openFailed()}>
              {(message) => (
                <p class="form-error" role="alert">
                  {message()}
                </p>
              )}
            </Show>
            <IncludedContext value={findIncluded(entry())}>
              <div class="entry-text">
                <Switch
                  fallback={
                    <EntrySections data={entry().data} onLink={(link) => void open(link)} />
                  }
                >
                  <Match when={entry().kind === "class"}>
                    <ClassView
                      entry={entry()}
                      find={findIncluded(entry())}
                      onLink={(link) => void open(link)}
                    />
                  </Match>
                  <Match when={entry().kind === "item"}>
                    <ItemFacts data={entry().data} onLink={(link) => void open(link)} />
                    <EntrySections data={entry().data} onLink={(link) => void open(link)} />
                  </Match>
                  <Match when={entry().kind === "subclass"}>
                    <SubclassView
                      entry={entry()}
                      find={findIncluded(entry())}
                      onLink={(link) => void open(link)}
                    />
                  </Match>
                </Switch>
              </div>
            </IncludedContext>
            <Show when={entry().class_levels}>
              {(levels) => (
                <p class="compendium__gained-at">
                  <strong>{m.compendium_gained_at()}</strong>{" "}
                  <For each={gainedAt(levels())}>
                    {(by, index) => (
                      <>
                        {index() > 0 ? ", " : ""}
                        <button
                          type="button"
                          class="entry-text__link"
                          onClick={() => void open(by.link)}
                        >
                          {by.label}
                        </button>
                      </>
                    )}
                  </For>
                </p>
              )}
            </Show>
          </article>
        )}
      </Show>
    </div>
  );
}

/**
 * The classes that gain a shared feature, each linking to its class: "Bard, Fighter, …".
 * A subclass feature names its subclass; a class's book shows only when two books have
 * a class of that name.
 */
export function gainedAt(levels: ClassLevel[]): { label: string; link: EntryLink }[] {
  const books = new Map<string, Set<string>>();
  for (const l of levels) {
    const set = books.get(l.class_name) ?? new Set<string>();
    set.add(l.class_source);
    books.set(l.class_name, set);
  }
  const seen = new Set<string>();
  const out: { label: string; link: EntryLink }[] = [];
  for (const l of levels) {
    const id = `${l.class_name}|${l.class_source}|${l.subclass ?? ""}`.toLowerCase();
    if (seen.has(id)) continue;
    seen.add(id);
    const book = (books.get(l.class_name)?.size ?? 0) > 1 ? ` (${l.class_source})` : "";
    out.push({
      label: `${l.class_name}${book}${l.subclass ? `: ${l.subclass}` : ""}`,
      link: { kind: "class", key: `${l.class_name}|${l.class_source}`.toLowerCase() },
    });
  }
  return out;
}

/** Looks up the entries the server sent along with `entry` (its features). */
function findIncluded(entry: CompendiumEntry): (link: EntryLink) => CompendiumEntry | undefined {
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

function EntrySections(props: {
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
