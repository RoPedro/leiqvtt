import { ApiRequestError, type Document, type DocumentVisibility } from "@leiqvtt/client-sdk";
import { createEffect, createSignal, Match, onSettled, Show, Switch } from "solid-js";
import { api } from "../api";
import { user } from "../auth";
import { AssetImage } from "../components/AssetImage";
import { ErrorDialog } from "../components/ErrorDialog";
import { initialValue } from "../components/initialValue";
import {
  closeDocument,
  documentSaved,
  findDocument,
  focusDocument,
  type OpenDocument,
} from "../documents";
import { findGame } from "../games";
import { renderMarkdown } from "../markdown";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { ClassicSheet } from "../sheet/ClassicSheet";
import { useSheet } from "../sheet/sheetStore";
import { ariaBool } from "./aria";
import { DeleteDocumentDialog, mayDelete } from "./DeleteDocumentDialog";
import { GripIcon } from "./icons";

const MIN_WIDTH = 320;
const MIN_HEIGHT = 220;
const KEY_PREFIX = "leiqvtt.layout.document.";
const IMAGE_TYPES = "image/png,image/jpeg,image/webp";
/** The server's limit (`ASSET_SIZE_MAX` in crates/protocol): bigger files aren't sent. */
export const IMAGE_SIZE_MAX = 10_000_000;
/** An upload that gets no answer (a proxy can swallow the server's 413) gives up. */
const UPLOAD_TIMEOUT_MS = 120_000;

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

let cascade = 0;

/** Where a document's window was last left in this browser, or a new cascaded spot. */
function initialBox(id: string): Box {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY_PREFIX + id) ?? "null") as Box | null;
    if (saved && [saved.x, saved.y, saved.w, saved.h].every(Number.isFinite))
      return clampBox(saved);
  } catch {
    // Unreadable: use a default.
  }
  cascade = (cascade + 1) % 6;
  return clampBox({ x: 120 + cascade * 32, y: 80 + cascade * 32, w: 460, h: 520 });
}

/** Keeps the title bar reachable inside the window. */
function clampBox(box: Box): Box {
  const w = Math.min(Math.max(box.w, MIN_WIDTH), window.innerWidth);
  const h = Math.min(Math.max(box.h, MIN_HEIGHT), window.innerHeight);
  return {
    w,
    h,
    x: Math.min(Math.max(box.x, 80 - w), window.innerWidth - 80),
    y: Math.min(Math.max(box.y, 0), window.innerHeight - 40),
  };
}

function saveBox(id: string, box: Box): void {
  try {
    localStorage.setItem(KEY_PREFIX + id, JSON.stringify(box));
  } catch {
    // Not fatal: the position just isn't remembered.
  }
}

export function visibilityText(visibility: DocumentVisibility): string {
  switch (visibility.type) {
    case "everyone":
      return m.document_visibility_everyone();
    case "players":
      return m.document_visibility_players({ count: visibility.data.user_ids.length });
    default:
      return m.document_visibility_hidden();
  }
}

function errorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "document_title_required":
      return m.document_error_title_required();
    case "document_title_too_long":
      return m.document_error_title_too_long();
    case "document_text_too_long":
      return m.document_error_text_too_long();
    case "document_version_conflict":
      return m.document_error_conflict();
    case "asset_too_large":
      return m.document_error_image_too_large();
    case "http_error":
      // No JSON error: a proxy in front of the server may turn its 413 into this.
      return error.status === 413 ? m.document_error_image_too_large() : m.import_error_network();
    case "asset_type_unsupported":
      return m.document_error_image_type();
    case "forbidden":
      return m.document_error_forbidden();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

/** The Sheet sub-tab: the classic sheet over the shared sheet store. */
function SheetTab(props: { gameId: string; documentId: string }) {
  const store = useSheet(props.gameId, props.documentId);
  return <ClassicSheet store={store} />;
}

/** A floating document window (docs/TODO.md §8). */
export function DocumentWindow(props: { window: OpenDocument; gameId: string; role: Role }) {
  const id = props.window.id;
  const temporary = props.window.temporary;
  const [document, setDocument] = createSignal<Document | undefined>(temporary?.document);
  const [failed, setFailed] = createSignal(false);
  const [tab, setTab] = createSignal<"overview" | "sheet">("overview");
  const [editing, setEditing] = createSignal(props.window.editing && !temporary);
  const [box, setBox] = createSignal<Box>(initialBox(id));
  const [now, setNow] = createSignal(Date.now());
  const [notice, setNotice] = createSignal<string | undefined>();

  const isGm = () => props.role === "gm";
  const owns = () => document()?.owner_id === user()?.id;
  const canEdit = () => !temporary && (isGm() || owns());
  const canDelete = () => {
    const current = document();
    return !temporary && current !== undefined && mayDelete(current, props.role, props.gameId);
  };
  const seconds = () => findGame(props.gameId)?.temporary_reveal_seconds ?? 30;
  const remaining = () =>
    temporary ? Math.max(0, Math.ceil((temporary.closesAt - now()) / 1000)) : 0;

  const reload = async () => {
    try {
      setDocument(await api.document(props.gameId, id));
      setFailed(false);
    } catch {
      setFailed(true);
    }
  };

  // Reload when someone else changes it (the list's version moves), unless editing.
  if (!temporary) {
    createEffect(
      () => findDocument(id)?.version,
      (version) => {
        if (version !== undefined && version !== document()?.version && !editing()) void reload();
      },
    );
  }

  onSettled(() => {
    if (!temporary) {
      if (!document()) void reload();
      return;
    }
    const timer = setInterval(() => {
      setNow(Date.now());
      if (Date.now() >= temporary.closesAt) closeDocument(props.window);
    }, 250);
    return () => clearInterval(timer);
  });

  // ── Moving and resizing ──
  let drag: { x: number; y: number; start: Box; mode: "move" | "resize" } | undefined;
  const startDrag = (event: PointerEvent, mode: "move" | "resize") => {
    if (event.button !== 0) return;
    if (mode === "move" && (event.target as Element).closest("button, a, input, select, textarea"))
      return;
    drag = { x: event.clientX, y: event.clientY, start: box(), mode };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    event.preventDefault();
  };
  const moveDrag = (event: PointerEvent) => {
    if (!drag) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    const start = drag.start;
    setBox(
      clampBox(
        drag.mode === "move"
          ? { ...start, x: start.x + dx, y: start.y + dy }
          : { ...start, w: start.w + dx, h: start.h + dy },
      ),
    );
  };
  const endDrag = () => {
    if (!drag) return;
    drag = undefined;
    if (!temporary) saveBox(id, box());
  };

  // ── Actions ──
  const run = async (action: () => Promise<void>) => {
    setNotice(undefined);
    try {
      await action();
    } catch (error) {
      setNotice(errorText(error));
    }
  };
  const reveal = (mode: "permanent" | "temporary") =>
    run(async () => {
      const updated = await api.revealDocument(props.gameId, id, { mode });
      setDocument(updated);
      documentSaved(updated);
      setNotice(
        mode === "permanent"
          ? m.document_revealed_notice()
          : m.document_revealed_temporary_notice({ seconds: seconds() }),
      );
    });
  const hide = () =>
    run(async () => {
      const updated = await api.hideDocument(props.gameId, id);
      setDocument(updated);
      documentSaved(updated);
    });
  const [deleting, setDeleting] = createSignal(false);
  const remove = () => setDeleting(true);

  const title = () => document()?.title ?? findDocument(id)?.title ?? "…";

  return (
    <section
      class={["doc-window", { "doc-window--temporary": temporary !== undefined }]}
      style={{
        left: `${box().x}px`,
        top: `${box().y}px`,
        width: `${box().w}px`,
        height: `${box().h}px`,
        "z-index": String(props.window.z),
      }}
      role="dialog"
      aria-label={title()}
      onPointerDown={() => focusDocument(props.window)}
    >
      <header
        class="doc-window__bar"
        onPointerDown={(event) => startDrag(event, "move")}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <h2 class="doc-window__title">{title()}</h2>
        <div class="doc-window__actions">
          <Show when={isGm() && document() && !temporary}>
            <button
              type="button"
              class="btn btn--small btn--primary"
              onClick={() => void reveal("permanent")}
            >
              {m.document_reveal()}
            </button>
            <button type="button" class="btn btn--small" onClick={() => void reveal("temporary")}>
              {m.document_reveal_temporary({ seconds: seconds() })}
            </button>
            <Show when={document()?.visibility.type !== "hidden"}>
              <button type="button" class="btn btn--small btn--ghost" onClick={() => void hide()}>
                {m.document_hide()}
              </button>
            </Show>
          </Show>
          <Show when={canEdit() && !editing()}>
            <button type="button" class="btn btn--small" onClick={() => setEditing(true)}>
              {m.games_edit()}
            </button>
          </Show>
          <button
            type="button"
            class="icon-button"
            aria-label={m.dialog_close()}
            title={m.dialog_close()}
            onClick={() => closeDocument(props.window)}
          >
            ×
          </button>
        </div>
      </header>

      <Show when={temporary}>
        <p class="doc-window__countdown" role="timer">
          {m.document_closes_in({ seconds: remaining() })}
        </p>
      </Show>
      <Show when={notice()}>
        <p class="doc-window__notice" role="status">
          {notice()}
        </p>
      </Show>

      <Show
        when={document()?.sheet !== null && document() !== undefined && !editing() && !temporary}
      >
        <div class="doc-window__tabs" role="tablist">
          <button
            type="button"
            role="tab"
            class="doc-window__tab"
            aria-selected={ariaBool(tab() === "overview")}
            onClick={() => setTab("overview")}
          >
            {m.document_tab_overview()}
          </button>
          <button
            type="button"
            role="tab"
            class="doc-window__tab"
            aria-selected={ariaBool(tab() === "sheet")}
            onClick={() => setTab("sheet")}
          >
            {m.document_tab_sheet()}
          </button>
        </div>
      </Show>

      <div class="doc-window__body">
        <Show
          when={document()}
          fallback={
            <p class={failed() ? "form-error" : "muted"}>
              {failed() ? m.document_load_error() : m.invite_loading()}
            </p>
          }
        >
          {(doc) => (
            <Switch>
              <Match when={editing()}>
                <DocumentEditor
                  document={doc()}
                  gameId={props.gameId}
                  isGm={isGm()}
                  canDelete={canDelete()}
                  onDelete={remove}
                  onDone={(saved) => {
                    if (saved) {
                      setDocument(saved);
                      documentSaved(saved);
                    }
                    setEditing(false);
                  }}
                  onReload={() => {
                    setEditing(false);
                    void reload();
                  }}
                />
              </Match>
              <Match when={tab() === "sheet" && doc().sheet !== null}>
                <SheetTab gameId={props.gameId} documentId={id} />
              </Match>
              <Match when={true}>
                <DocumentOverview document={doc()} isGm={isGm()} />
              </Match>
            </Switch>
          )}
        </Show>
      </div>

      <Show when={deleting() ? document() : undefined}>
        {(doc) => (
          <DeleteDocumentDialog
            document={doc()}
            gameId={props.gameId}
            onClose={() => setDeleting(false)}
          />
        )}
      </Show>

      <button
        type="button"
        class="doc-window__grip"
        aria-label={m.panel_resize({ panel: title() })}
        title={m.panel_resize({ panel: title() })}
        onPointerDown={(event) => startDrag(event, "resize")}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <GripIcon />
      </button>
    </section>
  );
}

/** "Character · by Ana · Revealed to everyone" (the last part for the GM only). */
function metaLine(document: Document, isGm: boolean): string {
  const parts: string[] = [];
  if (document.sheet) {
    parts.push(document.sheet === "pc" ? m.documents_kind_pc() : m.documents_kind_npc());
  }
  if (document.owner_name) parts.push(m.documents_owner({ name: document.owner_name }));
  if (isGm) parts.push(visibilityText(document.visibility));
  return parts.join(" · ");
}

function DocumentOverview(props: { document: Document; isGm: boolean }) {
  return (
    <div class="doc-overview">
      <Show when={props.document.image_asset_id} keyed>
        {(assetId) => (
          <AssetImage assetId={assetId} alt={props.document.title} class="doc-overview__image" />
        )}
      </Show>
      <p class="doc-overview__meta muted">{metaLine(props.document, props.isGm)}</p>
      <Show
        when={props.document.description.trim() !== ""}
        fallback={<p class="placeholder">{m.document_no_description()}</p>}
      >
        <div class="markdown" innerHTML={renderMarkdown(props.document.description)} />
      </Show>
      <Show when={props.isGm && props.document.gm_notes}>
        {(notes) => (
          <section class="doc-overview__gm-notes" aria-label={m.document_gm_notes()}>
            <h3 class="settings__group-title">{m.document_gm_notes()}</h3>
            <div class="markdown" innerHTML={renderMarkdown(notes())} />
          </section>
        )}
      </Show>
    </div>
  );
}

export function DocumentEditor(props: {
  document: Document;
  gameId: string;
  isGm: boolean;
  canDelete: boolean;
  onDelete: () => void;
  onDone: (saved: Document | undefined) => void;
  onReload: () => void;
}) {
  const [imageId, setImageId] = createSignal<string | null>(props.document.image_asset_id);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<{ text: string; conflict: boolean } | undefined>();

  // Uploading only blocks choosing another image; saving stays available (the form keeps
  // whatever image was chosen before).
  const [uploading, setUploading] = createSignal(false);
  // Upload problems get a dialog: the user picked a file and is waiting on it.
  const [uploadError, setUploadError] = createSignal<string | undefined>();
  const upload = async (file: File) => {
    if (file.size > IMAGE_SIZE_MAX) {
      setUploadError(m.document_error_image_too_large());
      return;
    }
    setUploading(true);
    try {
      const asset = await api.uploadAsset(
        props.gameId,
        file,
        AbortSignal.timeout(UPLOAD_TIMEOUT_MS),
      );
      setImageId(asset.id);
    } catch (e) {
      setUploadError(errorText(e));
    } finally {
      setUploading(false);
    }
  };

  const save = async (form: HTMLFormElement) => {
    const data = new FormData(form);
    const original = props.document;
    const title = String(data.get("title") ?? "").trim();
    const description = String(data.get("description") ?? "");
    const gmNotes = String(data.get("gm_notes") ?? "");
    const image = imageId();
    setBusy(true);
    setError(undefined);
    try {
      const saved = await api.updateDocument(props.gameId, original.id, {
        version: original.version,
        ...(title !== original.title ? { title } : {}),
        ...(description !== original.description ? { description } : {}),
        ...(props.isGm && gmNotes !== (original.gm_notes ?? "") ? { gm_notes: gmNotes } : {}),
        ...(image !== original.image_asset_id
          ? image === null
            ? { remove_image: true }
            : { image_asset_id: image }
          : {}),
      });
      props.onDone(saved);
    } catch (e) {
      const conflict = e instanceof ApiRequestError && e.code === "document_version_conflict";
      setError({ text: errorText(e), conflict });
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      class="form doc-editor"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy()) void save(event.currentTarget);
      }}
    >
      <label class="field">
        <span class="field__label">{m.document_title()}</span>
        <input
          name="title"
          type="text"
          required
          maxlength={120}
          ref={initialValue(props.document.title)}
        />
      </label>

      <div class="field">
        <span class="field__label">{m.document_image()}</span>
        <div class="doc-editor__image">
          <Show
            when={imageId()}
            keyed
            fallback={<span class="muted">{m.document_no_image()}</span>}
          >
            {(assetId) => <AssetImage assetId={assetId} alt="" class="doc-editor__preview" />}
          </Show>
          <label class="btn btn--small">
            {imageId() ? m.document_image_replace() : m.document_image_choose()}
            <input
              type="file"
              accept={IMAGE_TYPES}
              class="visually-hidden"
              disabled={uploading()}
              onChange={(event) => {
                const file = event.currentTarget.files?.[0];
                event.currentTarget.value = "";
                if (file) void upload(file);
              }}
            />
          </label>
          <Show when={imageId()}>
            <button
              type="button"
              class="btn btn--small btn--ghost"
              onClick={() => setImageId(null)}
            >
              {m.document_image_remove()}
            </button>
          </Show>
        </div>
        <span class="field__hint">{m.document_image_hint()}</span>
      </div>

      <label class="field">
        <span class="field__label">{m.document_description()}</span>
        <textarea
          class="doc-editor__text"
          name="description"
          rows={10}
          maxlength={20000}
          ref={initialValue(props.document.description)}
        />
        <span class="field__hint">{m.document_markdown_hint()}</span>
      </label>

      <Show when={props.isGm}>
        <label class="field">
          <span class="field__label">{m.document_gm_notes()}</span>
          <textarea
            class="doc-editor__text"
            name="gm_notes"
            rows={4}
            maxlength={20000}
            ref={initialValue(props.document.gm_notes ?? "")}
          />
          <span class="field__hint">{m.document_gm_notes_hint()}</span>
        </label>
      </Show>

      <Show when={error()}>
        {(problem) => (
          <div class="form-error" role="alert">
            {problem().text}{" "}
            <Show when={problem().conflict}>
              <button type="button" class="link-button" onClick={() => props.onReload()}>
                {m.document_reload()}
              </button>
            </Show>
          </div>
        )}
      </Show>

      <Show when={uploadError()}>
        {(message) => (
          <ErrorDialog
            title={m.document_image_error_title()}
            message={message()}
            onClose={() => setUploadError(undefined)}
          />
        )}
      </Show>

      <div class="doc-editor__buttons">
        <Show when={props.canDelete}>
          <button
            type="button"
            class="btn btn--ghost doc-editor__delete"
            onClick={() => props.onDelete()}
          >
            {m.document_delete()}
          </button>
        </Show>
        <button type="button" class="btn btn--ghost" onClick={() => props.onDone(undefined)}>
          {m.document_cancel()}
        </button>
        <button type="submit" class="btn btn--primary" disabled={busy()}>
          {m.document_save()}
        </button>
      </div>
    </form>
  );
}
