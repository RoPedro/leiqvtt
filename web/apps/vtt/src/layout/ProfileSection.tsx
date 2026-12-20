import { createSignal, Show } from "solid-js";
import { api } from "../api";
import { replaceUser, signOut, user } from "../auth";
import { initialValue } from "../components/initialValue";
import { accountErrorText } from "../pages/InvitePage";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

/** Settings → profile: display name, password change and signing out. */
export function ProfileSection() {
  const [message, setMessage] = createSignal<{ ok: boolean; text: string } | undefined>();
  const [busy, setBusy] = createSignal(false);

  const save = async (form: HTMLFormElement) => {
    const data = new FormData(form);
    const displayName = String(data.get("display_name") ?? "").trim();
    const current = String(data.get("current_password") ?? "");
    const next = String(data.get("new_password") ?? "");
    setBusy(true);
    setMessage(undefined);
    try {
      const updated = await api.updateMe({
        ...(displayName && displayName !== user()?.display_name
          ? { display_name: displayName }
          : {}),
        ...(next ? { current_password: current, new_password: next } : {}),
      });
      replaceUser(updated);
      for (const name of ["current_password", "new_password"]) {
        const input = form.elements.namedItem(name);
        if (input instanceof HTMLInputElement) input.value = "";
      }
      setMessage({ ok: true, text: m.profile_saved() });
    } catch (e) {
      setMessage({ ok: false, text: accountErrorText(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Show when={user()}>
      {(current) => (
        <section class="settings__group" aria-labelledby="profile-heading">
          <h3 id="profile-heading" class="settings__group-title">
            {m.profile_title()}
          </h3>
          <p class="settings__hint">
            {m.profile_username({ username: current().username })} ·{" "}
            {current().role === "admin" ? m.profile_role_admin() : m.profile_role_player()}
          </p>
          <form
            class="form"
            onSubmit={(event) => {
              event.preventDefault();
              if (!busy()) void save(event.currentTarget);
            }}
          >
            <label class="field">
              <span class="field__label">{m.profile_display_name()}</span>
              <input
                name="display_name"
                type="text"
                maxlength={40}
                ref={initialValue(current().display_name)}
              />
            </label>
            <label class="field">
              <span class="field__label">{m.profile_current_password()}</span>
              <input name="current_password" type="password" autocomplete="current-password" />
            </label>
            <label class="field">
              <span class="field__label">{m.profile_new_password()}</span>
              <input
                name="new_password"
                type="password"
                autocomplete="new-password"
                minlength={8}
              />
              <span class="field__hint">{m.profile_password_hint()}</span>
            </label>
            <Show when={message()}>
              {(note) => (
                <p class={note().ok ? "form-success" : "form-error"} role="status">
                  {note().text}
                </p>
              )}
            </Show>
            <button type="submit" class="btn btn--primary" disabled={busy()}>
              {m.profile_save()}
            </button>
          </form>
          <button
            type="button"
            class="btn btn--ghost"
            onClick={() => {
              void signOut().then(() => navigate("/auth"));
            }}
          >
            {m.top_sign_out()}
          </button>
        </section>
      )}
    </Show>
  );
}
