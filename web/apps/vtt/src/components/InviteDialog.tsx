import type { Invite, InviteExpiry } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import type { Game } from "../games";
import { accountErrorText } from "../pages/InvitePage";
import { m } from "../paraglide/messages.js";
import { formatDateTime } from "./format";
import { Modal } from "./Modal";

const EXPIRIES: readonly InviteExpiry[] = ["10m", "1h", "12h", "24h"];
const USES_MAX = 50;

function expiryLabel(expiry: InviteExpiry): string {
  switch (expiry) {
    case "10m":
      return m.invite_expiry_10m();
    case "1h":
      return m.invite_expiry_1h();
    case "12h":
      return m.invite_expiry_12h();
    default:
      return m.invite_expiry_24h();
  }
}

export function inviteLink(token: string): string {
  return `${window.location.origin}/invite/${encodeURIComponent(token)}`;
}

/**
 * The game card's Invite dialog: pick how many people may join and for how long, then
 * copy the link. The link is shown only right after it is created (the server keeps
 * only a hash of it); the list below shows the invites that can still be used.
 */
export function InviteDialog(props: { game: Game; onClose: () => void }) {
  const [uses, setUses] = createSignal(1);
  const [expiry, setExpiry] = createSignal<InviteExpiry>("1h");
  const [created, setCreated] = createSignal<Invite | undefined>();
  const [active, setActive] = createSignal<Invite[]>([]);
  const [copied, setCopied] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);

  const reload = async () => {
    try {
      setActive((await api.invites(props.game.id)).invites);
    } catch (e) {
      setError(accountErrorText(e));
    }
  };
  onSettled(() => {
    void reload();
  });

  const create = async () => {
    setBusy(true);
    setError(undefined);
    setCopied(false);
    try {
      setCreated(await api.createInvite(props.game.id, { uses: uses(), expires_in: expiry() }));
      await reload();
    } catch (e) {
      setError(accountErrorText(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      setCopied(false); // no clipboard access (plain http): the field is selectable
    }
  };

  return (
    <Modal title={m.invite_dialog_title({ name: props.game.name })} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy()) void create();
        }}
      >
        <div class="form-row">
          <label class="field">
            <span class="field__label">{m.invite_uses()}</span>
            <span class="stepper">
              <button
                type="button"
                class="stepper__button"
                aria-label={m.invite_uses_decrease()}
                disabled={uses() <= 1}
                onClick={() => setUses(Math.max(1, uses() - 1))}
              >
                −
              </button>
              <input
                class="stepper__value"
                type="number"
                min={1}
                max={USES_MAX}
                value={uses()}
                onChange={(event) => {
                  const value = Math.round(Number(event.currentTarget.value));
                  setUses(Number.isFinite(value) ? Math.min(USES_MAX, Math.max(1, value)) : 1);
                  event.currentTarget.value = String(uses());
                }}
              />
              <button
                type="button"
                class="stepper__button"
                aria-label={m.invite_uses_increase()}
                disabled={uses() >= USES_MAX}
                onClick={() => setUses(Math.min(USES_MAX, uses() + 1))}
              >
                +
              </button>
            </span>
          </label>
          <label class="field">
            <span class="field__label">{m.invite_expires_in()}</span>
            <select
              value={expiry()}
              onChange={(event) => setExpiry(event.currentTarget.value as InviteExpiry)}
            >
              <For each={EXPIRIES}>
                {(option) => <option value={option}>{expiryLabel(option)}</option>}
              </For>
            </select>
          </label>
        </div>
        <p class="field__hint">{m.invite_hint()}</p>
        <button type="submit" class="btn btn--primary" disabled={busy()}>
          {m.invite_generate()}
        </button>
      </form>

      <Show when={created()?.token}>
        {(token) => (
          <div class="invite-link">
            <span class="field__label">{m.invite_link_label()}</span>
            <div class="invite-link__row">
              <input
                class="invite-link__input"
                type="text"
                readonly
                value={inviteLink(token())}
                onFocus={(event) => event.currentTarget.select()}
                aria-label={m.invite_link_label()}
              />
              <button type="button" class="btn" onClick={() => void copy(inviteLink(token()))}>
                {copied() ? m.invite_copied() : m.invite_copy()}
              </button>
            </div>
            <p class="field__hint">{m.invite_link_once()}</p>
          </div>
        )}
      </Show>

      <Show when={error()}>
        <p class="form-error" role="alert">
          {error()}
        </p>
      </Show>

      <section class="invite-list" aria-labelledby="invite-list-heading">
        <h3 id="invite-list-heading" class="invite-list__title">
          {m.invite_active_title()}
        </h3>
        <Show when={active().length > 0} fallback={<p class="muted">{m.invite_active_empty()}</p>}>
          <ul class="source-list">
            <For each={active()} keyed={(invite) => invite.id}>
              {(invite) => (
                <li class="source-list__item">
                  <span class="source-list__name">
                    {m.invite_uses_left({
                      left: invite().uses_remaining,
                      total: invite().uses_total,
                    })}
                  </span>
                  <span class="muted">
                    {m.invite_expires_at({ date: formatDateTime(invite().expires_at) })}
                  </span>
                  <button
                    type="button"
                    class="link-button"
                    onClick={() => {
                      void api
                        .revokeInvite(props.game.id, invite().id)
                        .then(reload, (e: unknown) => setError(accountErrorText(e)));
                    }}
                  >
                    {m.invite_revoke()}
                  </button>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </section>
    </Modal>
  );
}
