// A small compendium search inside a sheet window: type, then pick an entry.

import type { CompendiumEntrySummary } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { m } from "../paraglide/messages.js";

const SEARCH_DELAY_MS = 250;
const SEARCH_LIMIT = 8;

/** Searches the game's compendium for entries of `kinds` and hands over the one picked. */
export function CompendiumPicker(props: {
  gameId: string;
  kinds: string[];
  label: string;
  placeholder: string;
  onPick: (entry: CompendiumEntrySummary) => void;
}) {
  const [results, setResults] = createSignal<CompendiumEntrySummary[] | undefined>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  onSettled(() => () => clearTimeout(timer));

  const search = (text: string) => {
    clearTimeout(timer);
    if (text.trim().length < 2) {
      setResults(undefined);
      return;
    }
    timer = setTimeout(async () => {
      try {
        const page = await api.compendiumSearch(props.gameId, {
          q: text.trim(),
          kinds: props.kinds,
          allEditions: allEditionsChoice(),
          limit: SEARCH_LIMIT,
        });
        setResults(page.entries);
      } catch {
        setResults([]);
      }
    }, SEARCH_DELAY_MS);
  };

  return (
    <div class="action-editor__search">
      <label class="field">
        <span class="field__label">{props.label}</span>
        <input
          type="search"
          placeholder={props.placeholder}
          onInput={(event) => search(event.currentTarget.value)}
        />
      </label>
      <Show when={results()}>
        {(list) => (
          <ul class="action-editor__results">
            <For each={list()} fallback={<li class="muted">{m.action_editor_search_none()}</li>}>
              {(entry) => (
                <li>
                  <button
                    type="button"
                    class="action-editor__result"
                    onClick={() => {
                      setResults(undefined);
                      props.onPick(entry);
                    }}
                  >
                    {entry.name} <span class="muted">({entry.source})</span>
                  </button>
                </li>
              )}
            </For>
          </ul>
        )}
      </Show>
    </div>
  );
}
