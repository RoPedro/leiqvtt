// Locale state for the UI. Paraglide's message functions read the current locale on each
// call, so components that show messages remount when it changes (see App.tsx). We switch
// without reloading the page so live game state survives a language change.

import { createSignal } from "solid-js";
import { getLocale, type Locale, locales, setLocale } from "./paraglide/runtime.js";

const [locale, setLocaleSignal] = createSignal<Locale>(getLocale());

export type { Locale };
export { locale, locales };

/** Native name of each locale, shown the same in every UI language. */
export const localeNames: Record<Locale, string> = {
  "pt-BR": "Português (Brasil)",
  "en-US": "English (US)",
};

export function changeLocale(next: Locale): void {
  setLocale(next, { reload: false });
  document.documentElement.lang = next;
  setLocaleSignal(next);
}
