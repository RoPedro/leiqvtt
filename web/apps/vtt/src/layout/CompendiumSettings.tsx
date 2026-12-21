import { createSignal, Show } from "solid-js";
import { findGame, updateGame } from "../games";
import { m } from "../paraglide/messages.js";

/** Settings → Compendium (GM only): what this game's compendium shows, for everyone. */
export function CompendiumSettings(props: { gameId: string }) {
  const game = () => findGame(props.gameId);
  const [failed, setFailed] = createSignal(false);
  const save = (change: Parameters<typeof updateGame>[1]) => {
    setFailed(false);
    updateGame(props.gameId, change).catch(() => setFailed(true));
  };
  return (
    <Show when={game()}>
      {(current) => (
        <section class="settings__group" aria-labelledby="compendium-settings-heading">
          <h3 id="compendium-settings-heading" class="settings__group-title">
            {m.settings_compendium_title()}
          </h3>
          <p class="settings__hint">{m.settings_compendium_hint()}</p>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().compendium_all_editions}
              onChange={(event) => save({ compendium_all_editions: event.currentTarget.checked })}
            />
            <span>
              <span class="settings__label">{m.settings_compendium_all_editions()}</span>
              <span class="settings__hint">{m.settings_compendium_all_editions_hint()}</span>
            </span>
          </label>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().compendium_show_playtest}
              onChange={(event) => save({ compendium_show_playtest: event.currentTarget.checked })}
            />
            <span>
              <span class="settings__label">{m.settings_compendium_playtest()}</span>
              <span class="settings__hint">{m.settings_compendium_playtest_hint()}</span>
            </span>
          </label>
          <label class="settings__row settings__row--check">
            <input
              type="checkbox"
              checked={current().compendium_show_universes_beyond}
              onChange={(event) =>
                save({ compendium_show_universes_beyond: event.currentTarget.checked })
              }
            />
            <span>
              <span class="settings__label">{m.settings_compendium_universes_beyond()}</span>
              <span class="settings__hint">{m.settings_compendium_universes_beyond_hint()}</span>
            </span>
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
