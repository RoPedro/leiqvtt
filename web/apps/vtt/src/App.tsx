import { Match, Show, Switch } from "solid-js";
import { locale } from "./i18n";
import { Shell } from "./layout/Shell";
import { AuthPage } from "./pages/AuthPage";
import { FirstStepsPage } from "./pages/FirstStepsPage";
import { GamePage, NotFound } from "./pages/GamePage";
import { GamesPage } from "./pages/GamesPage";
import { InvitePage } from "./pages/InvitePage";
import { m } from "./paraglide/messages.js";
import { route } from "./router";

/** Picks the page for the current route (router.ts holds the redirect rules). */
export function App() {
  // Remount on locale change so every message re-renders in the new language.
  // Layout state survives because it is saved in localStorage (layout/persist.ts).
  return (
    <Show when={locale()} keyed>
      {(_current) => (
        <Switch>
          <Match when={route().name === "auth"}>
            <AuthPage />
          </Match>
          <Match when={route().name === "first-steps"}>
            <FirstStepsPage />
          </Match>
          <Match when={route().name === "games"}>
            <GamesPage />
          </Match>
          <Match when={gameId()} keyed>
            {(id) => <GamePage gameId={id} />}
          </Match>
          <Match when={inviteToken()} keyed>
            {(token) => <InvitePage token={token} />}
          </Match>
          <Match when={route().name === "vtt-mockup"}>
            <Shell />
          </Match>
          <Match when={route().name === "not-found"}>
            <NotFound title={m.not_found_title()} />
          </Match>
        </Switch>
      )}
    </Show>
  );
}

function gameId(): string | undefined {
  const current = route();
  return current.name === "vtt" ? current.gameId : undefined;
}

function inviteToken(): string | undefined {
  const current = route();
  return current.name === "invite" ? current.token : undefined;
}
