import { Match, Show, Switch } from "solid-js";
import { locale } from "./i18n";
import { Shell } from "./layout/Shell";
import { Greeting } from "./pages/Greeting";

/**
 * Pages, chosen by path. Temporary: a real router comes with login and campaigns (M1).
 * Unknown paths show the greeting. The server answers every non-API path with index.html.
 */
function currentPage(): "greeting" | "vtt-mockup" {
  return window.location.pathname.replace(/\/+$/, "") === "/vtt-mockup" ? "vtt-mockup" : "greeting";
}

export function App() {
  const page = currentPage();
  // Remount on locale change so every message re-renders in the new language.
  // Layout state survives because it is saved in localStorage (layout/persist.ts).
  return (
    <Show when={locale()} keyed>
      {(_current) => (
        <Switch>
          <Match when={page === "vtt-mockup"}>
            <Shell />
          </Match>
          <Match when={page === "greeting"}>
            <Greeting />
          </Match>
        </Switch>
      )}
    </Show>
  );
}
