import { ApiRequestError } from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { api } from "../api";
import { Modal } from "../components/Modal";
import { documentSaved, openDocument } from "../documents";
import { findGame } from "../games";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { ChevronIcon } from "./icons";

export type NewKind = "document" | "pc" | "npc";
const KINDS: readonly NewKind[] = ["document", "pc", "npc"];

const kindLabel = (kind: NewKind) =>
  kind === "document"
    ? m.documents_new_document()
    : kind === "pc"
      ? m.documents_new_character()
      : m.documents_new_npc();

/**
 * What this user may create right now. Reactive: the game's settings arrive live
 * (`campaign_changed`), so a player's button locks and unlocks without a reload.
 */
export function creatable(role: Role, gameId: string, kind: NewKind): boolean {
  if (role === "gm") return true;
  return kind === "document" && findGame(gameId)?.players_can_create_documents === true;
}

/** "New ▾": opens on hover (or click / keyboard) with the kinds to create. */
export function NewDocumentMenu(props: { role: Role; gameId: string }) {
  const [open, setOpen] = createSignal(false);
  const [creating, setCreating] = createSignal<NewKind | undefined>();
  const locked = () => !creatable(props.role, props.gameId, "document");

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: hover opening is a mouse convenience; the button opens the menu from the keyboard
    <div
      class="new-doc"
      onMouseEnter={() => !locked() && setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocusOut={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") setOpen(false);
      }}
    >
      <button
        type="button"
        class={["btn btn--small btn--primary new-doc__button", { "btn--locked": locked() }]}
        aria-haspopup="menu"
        aria-expanded={open() ? "true" : "false"}
        aria-disabled={locked() ? "true" : undefined}
        title={locked() ? m.documents_locked_by_gm() : undefined}
        onClick={() => !locked() && setOpen(!open())}
      >
        {m.documents_new()}
        <ChevronIcon direction="down" />
      </button>
      <Show when={open() && !locked()}>
        <div class="new-doc__menu" role="menu">
          <For each={KINDS}>
            {(kind) => {
              const allowed = () => creatable(props.role, props.gameId, kind);
              return (
                <button
                  type="button"
                  role="menuitem"
                  class="new-doc__item"
                  aria-disabled={allowed() ? undefined : "true"}
                  title={allowed() ? undefined : m.documents_sheet_gm_only()}
                  onClick={() => {
                    if (!allowed()) return;
                    setOpen(false);
                    setCreating(kind);
                  }}
                >
                  {kindLabel(kind)}
                </button>
              );
            }}
          </For>
        </div>
      </Show>
      <Show when={creating()}>
        {(kind) => (
          <NewDocument gameId={props.gameId} kind={kind()} onClose={() => setCreating(undefined)} />
        )}
      </Show>
    </div>
  );
}

function createErrorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "document_creation_disabled":
      return m.documents_error_creation_disabled();
    case "document_sheet_gm_only":
      return m.documents_sheet_gm_only();
    case "forbidden":
      return m.document_error_forbidden();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

export function NewDocument(props: { gameId: string; kind: NewKind; onClose: () => void }) {
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);
  return (
    <Modal title={kindLabel(props.kind)} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={async (event) => {
          event.preventDefault();
          const title = String(new FormData(event.currentTarget).get("title") ?? "").trim();
          if (!title || busy()) return;
          setBusy(true);
          setError(undefined);
          try {
            const created = await api.createDocument(props.gameId, {
              title,
              ...(props.kind === "document" ? {} : { sheet: props.kind }),
            });
            documentSaved(created);
            openDocument(created.id, { editing: true });
            props.onClose();
          } catch (e) {
            setError(createErrorText(e));
          } finally {
            setBusy(false);
          }
        }}
      >
        <label class="field">
          <span class="field__label">{m.document_title()}</span>
          <input name="title" type="text" required maxlength={120} autofocus />
        </label>
        <p class="field__hint">
          {props.kind === "pc" ? m.documents_new_pc_hint() : m.documents_new_hint()}
        </p>
        <Show when={error()}>
          <p class="form-error" role="alert">
            {error()}
          </p>
        </Show>
        <button type="submit" class="btn btn--primary" disabled={busy()}>
          {m.documents_create()}
        </button>
      </form>
    </Modal>
  );
}
