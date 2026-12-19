import type { DocumentSummary } from "@leiqvtt/client-sdk";
import { createSignal, Show } from "solid-js";
import { api } from "../api";
import { user } from "../auth";
import { Modal } from "../components/Modal";
import { documentSaved } from "../documents";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";

/** Archiving is the GM's, or the owner's (the server decides; this only hides buttons). */
export function mayArchive(document: Pick<DocumentSummary, "owner_id">, role: Role): boolean {
  return role === "gm" || (document.owner_id !== null && document.owner_id === user()?.id);
}

/** Confirms moving a document to Archived: a heads-up, not a warning (docs/TODO.md §8). */
export function ArchiveDialog(props: {
  document: Pick<DocumentSummary, "id" | "title">;
  gameId: string;
  onClose: () => void;
  /** After the server confirmed it (the Archived count pumps for this user). */
  onArchived: () => void;
}) {
  const [busy, setBusy] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const archive = async () => {
    if (busy()) return;
    setBusy(true);
    setFailed(false);
    try {
      documentSaved(await api.archiveDocument(props.gameId, props.document.id));
      props.onArchived();
      props.onClose();
    } catch {
      setFailed(true);
      setBusy(false);
    }
  };
  return (
    <Modal title={m.document_archive_title()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          void archive();
        }}
      >
        <p>{m.document_archive_notice({ title: props.document.title })}</p>
        <Show when={failed()}>
          <p class="form-error" role="alert">
            {m.import_error_network()}
          </p>
        </Show>
        <div class="doc-editor__buttons">
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {m.document_cancel()}
          </button>
          <button type="submit" class="btn btn--primary" disabled={busy()}>
            {m.document_archive()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
