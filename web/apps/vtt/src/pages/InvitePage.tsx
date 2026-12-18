import { ApiRequestError, type InviteInfo } from "@leiqvtt/client-sdk";
import { createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";
import { startSession, user } from "../auth";
import { LanguagePicker } from "../components/LanguagePicker";
import { Link } from "../components/Link";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

/** Error codes that come back from registering, in the user's language. */
export function accountErrorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "username_invalid":
      return m.account_error_username_invalid();
    case "username_taken":
      return m.account_error_username_taken();
    case "display_name_invalid":
      return m.account_error_display_name_invalid();
    case "password_too_short":
      return m.account_error_password_too_short();
    case "password_too_long":
      return m.account_error_password_too_long();
    case "current_password_wrong":
      return m.account_error_current_password_wrong();
    case "invite_invalid":
      return m.invite_invalid_text();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

/**
 * `/invite/{token}`: someone opened an invite link. They pick a username and password
 * for this game; registering uses up one of the invite's uses and signs them in.
 */
export function InvitePage(props: { token: string }) {
  const [info, setInfo] = createSignal<InviteInfo | undefined>();
  const [invalid, setInvalid] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);

  onSettled(() => {
    api.inviteInfo(props.token).then(setInfo, () => setInvalid(true));
  });

  const submit = async (form: HTMLFormElement) => {
    const data = new FormData(form);
    const password = String(data.get("password") ?? "");
    if (password !== String(data.get("confirm") ?? "")) {
      setError(m.invite_passwords_differ());
      return;
    }
    setBusy(true);
    setError(undefined);
    try {
      const session = await api.register(props.token, {
        username: String(data.get("username") ?? ""),
        display_name: String(data.get("display_name") ?? ""),
        password,
      });
      await startSession(session);
      navigate("/auth", { replace: true }); // the router sends the player to their game
    } catch (e) {
      setError(accountErrorText(e));
      if (e instanceof ApiRequestError && e.code === "invite_invalid") setInvalid(true);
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
        </header>

        <Show
          when={!invalid()}
          fallback={
            <div class="form">
              <h2 class="section__title">{m.invite_invalid_title()}</h2>
              <p class="muted">{m.invite_invalid_text()}</p>
              <Link href="/auth" class="btn btn--block">
                {m.invite_go_sign_in()}
              </Link>
            </div>
          }
        >
          <Show when={info()} fallback={<p class="muted">{m.invite_loading()}</p>}>
            {(invite) => (
              <form
                class="form"
                onSubmit={(event) => {
                  event.preventDefault();
                  void submit(event.currentTarget);
                }}
              >
                <p class="eyebrow">{m.invite_eyebrow()}</p>
                <h2 class="section__title">{invite().campaign_name}</h2>
                <p class="muted">{m.invite_intro()}</p>
                <Show when={user()}>
                  {(current) => (
                    <p class="field__hint">
                      {m.invite_signed_in_note({ name: current().display_name })}
                    </p>
                  )}
                </Show>
                <label class="field">
                  <span class="field__label">{m.auth_username()}</span>
                  <input
                    name="username"
                    type="text"
                    autocomplete="username"
                    required
                    minlength={3}
                    maxlength={32}
                    pattern="[A-Za-z0-9._\-]+"
                    autofocus
                  />
                  <span class="field__hint">{m.invite_username_hint()}</span>
                </label>
                <label class="field">
                  <span class="field__label">{m.profile_display_name()}</span>
                  <input name="display_name" type="text" maxlength={40} />
                  <span class="field__hint">{m.invite_display_name_hint()}</span>
                </label>
                <label class="field">
                  <span class="field__label">{m.auth_password()}</span>
                  <input
                    name="password"
                    type="password"
                    autocomplete="new-password"
                    required
                    minlength={8}
                  />
                </label>
                <label class="field">
                  <span class="field__label">{m.invite_confirm_password()}</span>
                  <input
                    name="confirm"
                    type="password"
                    autocomplete="new-password"
                    required
                    minlength={8}
                  />
                </label>
                <Show when={error()}>
                  <p class="form-error" role="alert">
                    {error()}
                  </p>
                </Show>
                <button type="submit" class="btn btn--primary btn--block" disabled={busy()}>
                  {m.invite_submit()}
                </button>
              </form>
            )}
          </Show>
        </Show>
      </div>

      <footer class="center-page__footer">
        <LanguagePicker />
      </footer>
    </main>
  );
}
