import { ApiRequestError, type Document, type Player } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { m } from "../paraglide/messages.js";

/**
 * The GM's choice of who a document (and its sheet) belongs to (docs/TODO.md §3.6): one of
 * the game's players, or the GM. Saves as soon as it changes.
 */
export function AssignDocument(props: {
  document: Pick<Document, "id" | "owner_id">;
  gameId: string;
  onAssigned: (updated: Document) => void;
}) {
  const [players, setPlayers] = createSignal<Player[] | undefined>();
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();

  onSettled(() => {
    void api.players(props.gameId).then(
      (list) => setPlayers(list.players),
      () => setError(m.import_error_network()),
    );
  });

  const assign = async (select: HTMLSelectElement) => {
    const userId = select.value;
    setBusy(true);
    setError(undefined);
    try {
      props.onAssigned(
        await api.assignDocument(
          props.gameId,
          props.document.id,
          userId === "" ? {} : { user_id: userId },
        ),
      );
    } catch (e) {
      // Back to who it still belongs to.
      const owner = props.document.owner_id ?? "";
      select.value = (players() ?? []).some((player) => player.id === owner) ? owner : "";
      setError(
        e instanceof ApiRequestError && e.code === "document_assignee_invalid"
          ? m.document_error_assignee()
          : m.import_error_network(),
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div class="field">
      <Show when={players()}>
        {(list) => (
          <label class="field">
            <span class="field__label">{m.document_belongs_to()}</span>
            <select
              name="owner"
              class="settings__select"
              disabled={busy()}
              onChange={(event) => void assign(event.currentTarget)}
            >
              {/* Whoever isn't a player of the game is the GM. */}
              <option value="">{m.document_belongs_to_gm()}</option>
              <For each={list()} keyed={(player) => player.id}>
                {(player) => (
                  <option value={player().id} selected={player().id === props.document.owner_id}>
                    {player().display_name}
                  </option>
                )}
              </For>
            </select>
            <span class="field__hint">{m.document_belongs_to_hint()}</span>
          </label>
        )}
      </Show>
      <Show when={error()}>
        <p class="form-error" role="alert">
          {error()}
        </p>
      </Show>
    </div>
  );
}
