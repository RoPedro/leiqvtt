import type { ActorSummary } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { user } from "../auth";
import { m } from "../paraglide/messages.js";

/** Documents tab: the game's character sheets. Opening a sheet comes with phase 2. */
export function DocumentsTab(props: { gameId?: string | undefined }) {
  const [actors, setActors] = createSignal<ActorSummary[]>([]);
  const [failed, setFailed] = createSignal(false);

  onSettled(() => {
    const id = props.gameId;
    if (!id) return;
    api.actors(id).then(
      (list) => setActors(list.actors),
      () => setFailed(true),
    );
  });

  return (
    <div class="documents">
      <h2 class="sidebar__heading">{m.tab_documents()}</h2>
      <Show when={props.gameId} fallback={<p class="muted">{m.tab_documents_description()}</p>}>
        <h3 class="settings__group-title">{m.documents_sheets()}</h3>
        <Show when={failed()}>
          <p class="form-error">{m.documents_load_error()}</p>
        </Show>
        <Show
          when={actors().length > 0}
          fallback={<p class="placeholder">{m.documents_empty()}</p>}
        >
          <ul class="sheet-list">
            <For each={actors()} keyed={(actor) => actor.id}>
              {(actor) => (
                <li
                  class={[
                    "sheet-list__item",
                    { "sheet-list__item--mine": actor().owner_id === user()?.id },
                  ]}
                >
                  <span class="sheet-list__name">{actor().name}</span>
                  <span class="muted">
                    {actor().kind === "pc" ? m.documents_kind_pc() : m.documents_kind_npc()}
                    <Show when={actor().owner_name}>
                      {(owner) => <> · {m.documents_owner({ name: owner() })}</>}
                    </Show>
                  </span>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </div>
  );
}
