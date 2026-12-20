import { ApiRequestError, type DocumentSummary } from "@leiqvtt/client-sdk";
import { createSignal, Show } from "solid-js";
import { api } from "../api";
import { user } from "../auth";
import { Modal } from "../components/Modal";
import { documentDeleted } from "../documents";
import { findGame } from "../games";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";

/**
 * Whether this user may delete a document (the server decides; this only hides the
 * button): the GM always; the owner for handouts, and for their sheet when the game's
 * Players setting allows it.
 */
export function mayDelete(
  document: Pick<DocumentSummary, "owner_id" | "sheet">,
  role: Role,
  gameId: string,
): boolean {
  if (role === "gm") return true;
  if (document.owner_id === null || document.owner_id !== user()?.id) return false;
  return document.sheet === null || findGame(gameId)?.players_can_delete_sheets === true;
}

/**
 * The name to type before a sheet document can be deleted: whoever holds the sheet (the
 * player for a PC). A document without an owner is the GM's, so the GM types their own.
 */
export function confirmationName(document: Pick<DocumentSummary, "owner_name">): string {
  return document.owner_name ?? user()?.display_name ?? "";
}

/**
 * Confirms a permanent delete (docs/TODO.md §8). Documents with a sheet also ask for the
 * sheet holder's name, typed exactly, so a PC is never deleted by a stray click.
 */
export function DeleteDocumentDialog(props: {
  document: Pick<DocumentSummary, "id" | "title" | "sheet" | "owner_name">;
  gameId: string;
  onClose: () => void;
}) {
  const [typed, setTyped] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();
  const hasSheet = () => props.document.sheet !== null;
  const name = () => confirmationName(props.document);
  const confirmed = () => !hasSheet() || typed().trim() === name();

  const remove = async () => {
    if (!confirmed() || busy()) return;
    setBusy(true);
    setError(undefined);
    try {
      await api.deleteDocument(props.gameId, props.document.id);
      documentDeleted(props.document.id);
      props.onClose();
    } catch (e) {
      setError(
        e instanceof ApiRequestError && e.code === "forbidden"
          ? m.document_error_forbidden()
          : m.import_error_network(),
      );
      setBusy(false);
    }
  };

  return (
    <Modal title={m.document_delete_title()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          void remove();
        }}
      >
        <p>
          {hasSheet()
            ? m.document_delete_sheet_warning({ title: props.document.title })
            : m.document_delete_warning({ title: props.document.title })}
        </p>
        <Show when={hasSheet()}>
          <label class="field">
            <span class="field__label">{m.document_delete_type_name({ name: name() })}</span>
            <input
              name="confirm_name"
              type="text"
              autocomplete="off"
              spellcheck={false}
              value={typed()}
              onInput={(event) => setTyped(event.currentTarget.value)}
            />
          </label>
        </Show>
        <Show when={error()}>
          <p class="form-error" role="alert">
            {error()}
          </p>
        </Show>
        <div class="doc-editor__buttons">
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {m.document_cancel()}
          </button>
          <button type="submit" class="btn btn--danger" disabled={!confirmed() || busy()}>
            {m.document_delete_forever()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
