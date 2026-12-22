// A floating window to read a feature. Links in the text open in the same window, with
// what the reader's own compendium shows; "Back" returns.

import { ApiRequestError } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { EntryBody } from "../compendiumEntry";
import type { EntryLink } from "../compendiumText";
import { FloatingWindow } from "../layout/FloatingWindow";
import { m } from "../paraglide/messages.js";
import { closeEntryWindow, type EntryPage, focusEntryWindow, type OpenEntry } from "./entryWindows";
import { featureErrorText } from "./featureText";

/** A page for one compendium entry, as this reader may see it. */
export async function entryPage(gameId: string, link: EntryLink): Promise<EntryPage> {
  const entry = await api.compendiumEntry(gameId, link.kind, link.key, allEditionsChoice());
  return { title: entry.name, meta: entry.source_name, entries: [entry] };
}

export function EntryWindow(props: { window: OpenEntry }) {
  const { key, gameId, title, load } = props.window;
  /** Pages opened, newest last. */
  const [pages, setPages] = createSignal<EntryPage[]>([]);
  const [error, setError] = createSignal<string | undefined>();
  const page = () => pages().at(-1);

  const open = async (next: () => Promise<EntryPage>) => {
    setError(undefined);
    try {
      const loaded = await next();
      setPages([...pages(), loaded]);
    } catch (e) {
      setError(featureErrorText(e instanceof ApiRequestError ? e.code : "network"));
    }
  };
  onSettled(() => void open(load));

  return (
    <FloatingWindow
      title={page()?.title ?? title}
      size={{ w: 460, h: 480 }}
      z={props.window.z}
      class="entry-window"
      onFocus={() => focusEntryWindow(key)}
      onClose={() => closeEntryWindow(key)}
    >
      <div class="doc-window__body">
        <Show when={pages().length > 1}>
          <button
            type="button"
            class="link-button"
            onClick={() => {
              setError(undefined);
              setPages(pages().slice(0, -1));
            }}
          >
            ← {m.compendium_back()}
          </button>
        </Show>
        <Show when={error()}>
          {(text) => (
            <p class="form-error" role="alert">
              {text()}
            </p>
          )}
        </Show>
        <Show when={!page() && !error()}>
          <p class="muted">{m.sheet_loading()}</p>
        </Show>
        <Show when={page()}>
          {(shown) => (
            <>
              <p class="compendium__result-meta">{shown().meta}</p>
              <For each={shown().entries}>
                {(entry) => (
                  <section class="entry-window__part">
                    <Show when={shown().entries.length > 1}>
                      <h4 class="compendium__section">{entry.name}</h4>
                    </Show>
                    <EntryBody
                      entry={entry}
                      onLink={(link) => void open(() => entryPage(gameId, link))}
                    />
                  </section>
                )}
              </For>
            </>
          )}
        </Show>
      </div>
    </FloatingWindow>
  );
}
