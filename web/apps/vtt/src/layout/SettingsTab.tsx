import { For, Show } from "solid-js";
import { changeLocale, type Locale, locale, localeNames, locales } from "../i18n";
import { animationsDisabled, setAnimationsDisabled } from "../motion";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { PlayersSettings } from "./PlayersSettings";
import { ProfileSection } from "./ProfileSection";

/** Settings tab of the right sidebar. Animations and language are saved in this browser. */
export function SettingsTab(props: { gameId?: string | undefined; role: Role }) {
  return (
    <div class="settings">
      <h2 class="sidebar__heading">{m.tab_settings()}</h2>

      <label class="settings__row settings__row--check">
        <input
          type="checkbox"
          checked={animationsDisabled()}
          onChange={(event) => setAnimationsDisabled(event.currentTarget.checked)}
        />
        <span>
          <span class="settings__label">{m.settings_disable_animations()}</span>
          <span class="settings__hint">{m.settings_disable_animations_hint()}</span>
        </span>
      </label>

      <label class="settings__row">
        <span class="settings__label">{m.language_label()}</span>
        <select
          class="settings__select"
          value={locale()}
          onChange={(event) => changeLocale(event.currentTarget.value as Locale)}
        >
          <For each={locales}>{(code) => <option value={code}>{localeNames[code]}</option>}</For>
        </select>
      </label>

      <Show when={props.role === "gm" ? props.gameId : undefined}>
        {(gameId) => <PlayersSettings gameId={gameId()} />}
      </Show>

      <ProfileSection />
    </div>
  );
}
