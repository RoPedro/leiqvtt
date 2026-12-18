import { ApiRequestError, type GameChoice } from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { signIn } from "../auth";
import { LanguagePicker } from "../components/LanguagePicker";
import { ServerStatus } from "../layout/ServerStatus";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

/**
 * `/auth`: sign in. When the same username and password open accounts in several games
 * (players have one account per game), the server asks which game, and so do we.
 */
export function AuthPage() {
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);
  const [choices, setChoices] = createSignal<GameChoice[] | undefined>();
  let credentials = { username: "", password: "" };

  const attempt = async (campaignId?: string) => {
    setBusy(true);
    setError(undefined);
    try {
      const response = await signIn(credentials.username, credentials.password, campaignId);
      if (response.type === "choose_game") setChoices(response.data.games);
      else navigate("/auth", { replace: true }); // the router sends us onward
    } catch (e) {
      setError(
        e instanceof ApiRequestError && e.code === "invalid_credentials"
          ? m.auth_error()
          : m.import_error_network(),
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <main class="center-page">
      <div class="center-page__card auth">
        <header class="auth__header">
          <img src="/favicon.svg" alt="" width="56" height="56" />
          <h1 class="brand-title">LeiqVTT</h1>
          <p class="muted">{m.auth_subtitle()}</p>
        </header>

        <Show
          when={choices()}
          fallback={
            <form
              class="form"
              onSubmit={(event) => {
                event.preventDefault();
                const data = new FormData(event.currentTarget);
                credentials = {
                  username: String(data.get("username") ?? ""),
                  password: String(data.get("password") ?? ""),
                };
                void attempt();
              }}
            >
              <label class="field">
                <span class="field__label">{m.auth_username()}</span>
                <input name="username" type="text" autocomplete="username" required autofocus />
              </label>
              <label class="field">
                <span class="field__label">{m.auth_password()}</span>
                <input name="password" type="password" autocomplete="current-password" required />
              </label>
              <Show when={error()}>
                <p class="form-error" role="alert">
                  {error()}
                </p>
              </Show>
              <button type="submit" class="btn btn--primary btn--block" disabled={busy()}>
                {m.auth_submit()}
              </button>
            </form>
          }
        >
          {(games) => (
            <div class="form">
              <p class="muted">{m.auth_choose_game()}</p>
              <ul class="choice-list">
                <For each={games()}>
                  {(game) => (
                    <li>
                      <button
                        type="button"
                        class="btn btn--block"
                        disabled={busy()}
                        onClick={() => void attempt(game.campaign_id)}
                      >
                        {game.campaign_name}
                      </button>
                    </li>
                  )}
                </For>
              </ul>
              <Show when={error()}>
                <p class="form-error" role="alert">
                  {error()}
                </p>
              </Show>
              <button type="button" class="link-button" onClick={() => setChoices(undefined)}>
                {m.auth_back()}
              </button>
            </div>
          )}
        </Show>
      </div>

      <footer class="center-page__footer">
        <ServerStatus />
        <LanguagePicker />
      </footer>
    </main>
  );
}
