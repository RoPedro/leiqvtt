import type { DocumentSummary } from "@leiqvtt/client-sdk";
import type { JSX } from "@solidjs/web";
import { createSignal, For, Show } from "solid-js";
import { api } from "../api";
import { user } from "../auth";
import { documentSaved, documents, documentsLoadFailed, openDocument } from "../documents";
import { dragToMap } from "../mapDrag";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { ArchiveDialog, mayArchive } from "./ArchiveDialog";
import { DeleteDocumentDialog, mayDelete } from "./DeleteDocumentDialog";
import { visibilityText } from "./DocumentWindow";
import { ArchiveIcon, ChevronIcon, TrashIcon } from "./icons";
import { NewDocumentMenu } from "./NewDocumentMenu";
import { loadBoolean, save } from "./persist";

type GroupId = "characters" | "npcs" | "handouts" | "archived";

/** Documents tab: characters, NPCs, handouts, and the archived ones below. */
export function DocumentsTab(props: { gameId?: string | undefined; role: Role }) {
  const [query, setQuery] = createSignal("");
  // Bumped when this user archives something: the Archived count pumps (theirs only).
  const [archivePulse, setArchivePulse] = createSignal(0);
  const [notice, setNotice] = createSignal<string | undefined>();

  const matching = () => {
    const words = query().trim().toLocaleLowerCase();
    return words === ""
      ? documents()
      : documents().filter((doc) => doc.title.toLocaleLowerCase().includes(words));
  };
  const active = () => matching().filter((doc) => !doc.archived);
  const groups = (): { id: GroupId; title: string; items: DocumentSummary[] }[] => [
    {
      id: "characters",
      title: m.documents_characters(),
      items: active().filter((doc) => doc.sheet === "pc"),
    },
    { id: "npcs", title: m.documents_npcs(), items: active().filter((doc) => doc.sheet === "npc") },
    {
      id: "handouts",
      title: m.documents_handouts(),
      items: active().filter((doc) => doc.sheet === null),
    },
    {
      id: "archived",
      title: m.documents_archived(),
      items: matching().filter((doc) => doc.archived),
    },
  ];

  return (
    <div class="documents">
      <h2 class="sidebar__heading">{m.tab_documents()}</h2>
      <Show when={props.gameId} fallback={<p class="muted">{m.tab_documents_description()}</p>}>
        {(gameId) => (
          <>
            <div class="documents__toolbar">
              <input
                class="documents__search"
                type="search"
                placeholder={m.documents_search()}
                aria-label={m.documents_search()}
                value={query()}
                onInput={(event) => setQuery(event.currentTarget.value)}
              />
              <NewDocumentMenu role={props.role} gameId={gameId()} />
            </div>
            <Show when={documentsLoadFailed()}>
              <p class="form-error">{m.documents_load_error()}</p>
            </Show>
            <Show when={notice()}>
              <p class="form-error" role="alert">
                {notice()}
              </p>
            </Show>
            <For each={groups()} keyed={(group) => group.id}>
              {(group) => (
                <DocumentGroup
                  id={group().id}
                  title={group().title}
                  items={group().items}
                  role={props.role}
                  gameId={gameId()}
                  pulse={group().id === "archived" ? archivePulse() : 0}
                  onArchived={() => setArchivePulse(archivePulse() + 1)}
                  onError={setNotice}
                />
              )}
            </For>
          </>
        )}
      </Show>
    </div>
  );
}

function DocumentGroup(props: {
  id: GroupId;
  title: string;
  items: DocumentSummary[];
  role: Role;
  gameId: string;
  /** Changes when the count should pump (0: never pumped). */
  pulse: number;
  onArchived: () => void;
  onError: (message: string | undefined) => void;
}) {
  const key = `documents.collapsed.${props.id}`;
  const [collapsed, setCollapsed] = createSignal(loadBoolean(key, false));
  const [deleting, setDeleting] = createSignal<DocumentSummary | undefined>();
  const [archiving, setArchiving] = createSignal<DocumentSummary | undefined>();
  const bodyId = `documents-group-${props.id}`;
  const archived = () => props.id === "archived";

  const toggle = () => {
    // Solid 2 applies writes on the next tick: save the new value, not a re-read.
    const next = !collapsed();
    setCollapsed(next);
    save(key, next);
  };

  const unarchive = async (doc: DocumentSummary) => {
    props.onError(undefined);
    try {
      documentSaved(await api.unarchiveDocument(props.gameId, doc.id));
    } catch {
      props.onError(m.import_error_network());
    }
  };

  const count = (): JSX.Element => <span class="muted">({props.items.length})</span>;

  return (
    <section class={["doc-group", { "doc-group--collapsed": collapsed() }]}>
      <h3 class="doc-group__heading">
        <button
          type="button"
          class="doc-group__toggle"
          aria-expanded={collapsed() ? "false" : "true"}
          aria-controls={bodyId}
          onClick={toggle}
        >
          <span class="doc-group__chevron">
            <ChevronIcon direction="down" />
          </span>
          <span class="doc-group__title">{props.title}</span>{" "}
          {/* Keyed by the pulse: a new element per archive restarts the pump animation. */}
          <For each={[props.pulse]} keyed={(pulse) => pulse}>
            {() => (
              <span class={props.pulse > 0 ? "doc-group__count--pump" : undefined}>{count()}</span>
            )}
          </For>
        </button>
      </h3>
      <div class="doc-group__body" id={bodyId} inert={collapsed()}>
        <div class="doc-group__inner">
          <Show
            when={props.items.length > 0}
            fallback={<p class="placeholder">{m.documents_empty()}</p>}
          >
            <ul class="sheet-list">
              <For each={props.items} keyed={(doc) => doc.id}>
                {(doc) => (
                  <li
                    class="doc-row"
                    draggable={props.role === "gm" ? "true" : "false"}
                    onDragStart={(event) => dragToMap(event, "document", doc().id)}
                  >
                    <button
                      type="button"
                      class={[
                        "sheet-list__item",
                        "doc-row__open",
                        { "sheet-list__item--mine": doc().owner_id === user()?.id },
                      ]}
                      onClick={() => openDocument(doc().id)}
                    >
                      <span class="sheet-list__name">{doc().title}</span>
                      <span class="muted">
                        <Show when={doc().owner_name}>
                          {/* Read here, not in a callback: that would run once and keep the
                              old name when the document changes hands. */}
                          {m.documents_owner({ name: doc().owner_name ?? "" })}
                        </Show>
                        <Show when={props.role === "gm"}>
                          <Show when={doc().owner_name}> · </Show>
                          {visibilityText(doc().visibility)}
                        </Show>
                      </span>
                    </button>
                    <div class="doc-row__actions">
                      <Show when={mayArchive(doc(), props.role)}>
                        <button
                          type="button"
                          class="icon-button doc-row__archive"
                          aria-label={
                            archived()
                              ? m.document_unarchive_named({ title: doc().title })
                              : m.document_archive_named({ title: doc().title })
                          }
                          title={
                            archived()
                              ? m.document_unarchive_named({ title: doc().title })
                              : m.document_archive_named({ title: doc().title })
                          }
                          onClick={() => (archived() ? void unarchive(doc()) : setArchiving(doc()))}
                        >
                          <ArchiveIcon direction={archived() ? "out" : "in"} />
                        </button>
                      </Show>
                      <Show when={mayDelete(doc(), props.role, props.gameId)}>
                        <button
                          type="button"
                          class="icon-button doc-row__delete"
                          aria-label={m.document_delete_named({ title: doc().title })}
                          title={m.document_delete_named({ title: doc().title })}
                          onClick={() => setDeleting(doc())}
                        >
                          <TrashIcon />
                        </button>
                      </Show>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </div>
      </div>
      <Show when={deleting()}>
        {(doc) => (
          <DeleteDocumentDialog
            document={doc()}
            gameId={props.gameId}
            onClose={() => setDeleting(undefined)}
          />
        )}
      </Show>
      <Show when={archiving()}>
        {(doc) => (
          <ArchiveDialog
            document={doc()}
            gameId={props.gameId}
            onClose={() => setArchiving(undefined)}
            onArchived={props.onArchived}
          />
        )}
      </Show>
    </section>
  );
}
