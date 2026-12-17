import { createSignal, Show } from "solid-js";
import { LanguagePicker } from "../components/LanguagePicker";
import { ServerStatus } from "../layout/ServerStatus";
import { signIn } from "../mock/auth";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

/** `/auth`: the first screen. MOCK sign-in with `dev` / `dev` (see mock/auth.ts). */
export function AuthPage() {
  const [failed, setFailed] = createSignal(false);

  return (
    <main class="center-page">
      <div class="center-page__card auth">
        <header class="auth__header">
          <img src="/favicon.svg" alt="" width="56" height="56" />
          <h1 class="brand-title">LeiqVTT</h1>
          <p class="muted">{m.auth_subtitle()}</p>
        </header>

        <form
          class="form"
          onSubmit={(event) => {
            event.preventDefault();
            const data = new FormData(event.currentTarget);
            const ok = signIn(
              String(data.get("username") ?? ""),
              String(data.get("password") ?? ""),
            );
            setFailed(!ok);
            if (ok) navigate("/auth", { replace: true }); // the guard sends us onward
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
          <Show when={failed()}>
            <p class="form-error" role="alert">
              {m.auth_error()}
            </p>
          </Show>
          <button type="submit" class="btn btn--primary btn--block">
            {m.auth_submit()}
          </button>
        </form>
      </div>

      <footer class="center-page__footer">
        <ServerStatus />
        <LanguagePicker />
      </footer>
    </main>
  );
}
