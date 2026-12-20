import { createSignal, For, Show } from "solid-js";
import { findGame, updateGame } from "../games";
import { m } from "../paraglide/messages.js";

const SECONDS = [10, 30, 60, 90, 120] as const;

/** Settings → Players (GM only): per-game settings, saved on the server. */
export function PlayersSettings(props: { gameId: string }) {
  const game = () => findGame(props.gameId);
  const [failed, setFailed] = createSignal(false);
  const save = (change: Parameters<typeof updateGame>[1]) => {
    setFailed(false);
    updateGame(props.gameId, change).catch(() => setFailed(true));
  };
  return (
    <Show when={game()}>
      {(current) => (
        <section class="settings__group" aria-labelledby="players-settings-heading">
          <h3 id="players-settings-heading" class="settings__group-title">
            {m.settings_players_title()}
          </h3>
          <p class="settings__hint">{m.settings_players_hint()}</p>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().players_can_create_documents}
              onChange={(event) =>
                save({ players_can_create_documents: event.currentTarget.checked })
              }
            />
            <span>
              <span class="settings__label">{m.settings_players_create_documents()}</span>
              <span class="settings__hint">{m.settings_players_create_documents_hint()}</span>
            </span>
          </label>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().players_can_delete_sheets}
              onChange={(event) => save({ players_can_delete_sheets: event.currentTarget.checked })}
            />
            <span>
              <span class="settings__label">{m.settings_players_delete_sheets()}</span>
              <span class="settings__hint">{m.settings_players_delete_sheets_hint()}</span>
            </span>
          </label>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().players_can_see_monsters}
              onChange={(event) => save({ players_can_see_monsters: event.currentTarget.checked })}
            />
            <span>
              <span class="settings__label">{m.settings_players_see_monsters()}</span>
              <span class="settings__hint">{m.settings_players_see_monsters_hint()}</span>
            </span>
          </label>
          <label class="settings__row">
            <span class="settings__label">{m.settings_players_reveal_seconds()}</span>
            <select
              class="settings__select"
              value={String(current().temporary_reveal_seconds)}
              onChange={(event) =>
                save({ temporary_reveal_seconds: Number(event.currentTarget.value) })
              }
            >
              <For each={SECONDS}>
                {(seconds) => (
                  <option value={String(seconds)}>{m.settings_seconds({ seconds })}</option>
                )}
              </For>
            </select>
          </label>
          <Show when={failed()}>
            <p class="form-error" role="alert">
              {m.settings_players_save_error()}
            </p>
          </Show>
        </section>
      )}
    </Show>
  );
}
