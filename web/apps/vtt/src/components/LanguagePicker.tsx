import { For } from "solid-js";
import { changeLocale, type Locale, locale, localeNames, locales } from "../i18n";
import { m } from "../paraglide/messages.js";

/** Language selector for pages outside the game (the game has it in the Settings tab). */
export function LanguagePicker() {
  return (
    <label class="language-picker">
      <span>{m.language_label()}</span>
      <select
        value={locale()}
        onChange={(event) => changeLocale(event.currentTarget.value as Locale)}
      >
        <For each={locales}>{(code) => <option value={code}>{localeNames[code]}</option>}</For>
      </select>
    </label>
  );
}
