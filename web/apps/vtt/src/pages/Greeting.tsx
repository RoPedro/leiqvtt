import { For } from "solid-js";
import { changeLocale, type Locale, locale, localeNames, locales } from "../i18n";
import { ServerStatus } from "../layout/ServerStatus";
import { m } from "../paraglide/messages.js";

/** Landing page at `/`. */
export function Greeting() {
  return (
    <main class="greeting">
      <header class="greeting__header">
        <img class="greeting__logo" src="/favicon.svg" alt="" width="72" height="72" />
        <h1 class="greeting__title">LeiqVTT</h1>
        <p class="greeting__welcome">{m.greeting_welcome()}</p>
        <p class="greeting__tagline">{m.greeting_tagline()}</p>
      </header>

      <section class="greeting__status">
        <ServerStatus />
      </section>

      <p class="greeting__soon">{m.greeting_coming_soon()}</p>
      <a class="greeting__link" href="/vtt-mockup">
        {m.greeting_mockup_link()}
      </a>

      <label class="greeting__language">
        <span>{m.language_label()}</span>
        <select
          value={locale()}
          onChange={(event) => changeLocale(event.currentTarget.value as Locale)}
        >
          <For each={locales}>{(code) => <option value={code}>{localeNames[code]}</option>}</For>
        </select>
      </label>
    </main>
  );
}
