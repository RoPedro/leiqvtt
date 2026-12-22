// The open game's documents (docs/TODO.md §8): the list for the Documents tab, the
// windows open on screen, and reveal popups. Kept current by the live connection; the
// server already filtered everything to what this user may see.

import type { Document, DocumentSummary } from "@leiqvtt/client-sdk";
import { createSignal, onSettled } from "solid-js";
import { api } from "./api";
import { applyCampaign } from "./games";
import { subscribeGame } from "./live";

/** An open window. `temporary` windows show the popup's copy and close on their own. */
export interface OpenDocument {
  id: string;
  /** Stacking order: the highest is in front. */
  z: number;
  /** Open in edit mode (right after creating). */
  editing: boolean;
  temporary?: { document: Document; closesAt: number } | undefined;
}

const [summaries, setSummaries] = createSignal<DocumentSummary[]>([]);
const [loadFailed, setLoadFailed] = createSignal(false);
const [open, setOpen] = createSignal<OpenDocument[]>([]);
/** Counts `sheet_changed` frames per document, so open sheets know to re-read. */
const [sheetChanges, setSheetChanges] = createSignal<Record<string, number>>({});
let topZ = 1;

/** Changes each time someone changes the sheet of `documentId`. */
export function sheetChangeCount(documentId: string): number {
  return sheetChanges()[documentId] ?? 0;
}

/** A stacking order above every open window (document windows and sheet editors share it). */
export function raiseZ(): number {
  topZ += 1;
  return topZ;
}

export { loadFailed as documentsLoadFailed, open as openDocuments, summaries as documents };

const collator = () => new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

function sorted(list: DocumentSummary[]): DocumentSummary[] {
  const compare = collator();
  return [...list].sort((a, b) => compare.compare(a.title, b.title));
}

export function findDocument(id: string): DocumentSummary | undefined {
  return summaries().find((summary) => summary.id === id);
}

/** Opens a document, or brings it to the front if it's already open. */
export function openDocument(id: string, options: { editing?: boolean } = {}): void {
  topZ += 1;
  const existing = open().find((window) => window.id === id && !window.temporary);
  if (existing) {
    setOpen(
      open().map((window) =>
        window === existing
          ? { ...window, z: topZ, editing: window.editing || options.editing === true }
          : window,
      ),
    );
    return;
  }
  setOpen([...open(), { id, z: topZ, editing: options.editing === true }]);
}

export function closeDocument(window: OpenDocument): void {
  setOpen(open().filter((each) => each !== window));
}

export function focusDocument(window: OpenDocument): void {
  if (window.z === topZ) return;
  topZ += 1;
  setOpen(open().map((each) => (each === window ? { ...each, z: topZ } : each)));
}

function upsert(summary: DocumentSummary): void {
  setSummaries(sorted([...summaries().filter((each) => each.id !== summary.id), summary]));
}

function remove(id: string): void {
  setSummaries(summaries().filter((each) => each.id !== id));
  setOpen(open().filter((window) => window.id !== id || window.temporary));
}

/** After a create or edit by this user (the live event follows, too). */
export function documentSaved(document: Document): void {
  // Only the summary fields: the list doesn't keep the texts.
  const { id, campaign_id, title, sheet, image_asset_id, owner_id, owner_name } = document;
  const { visibility, archived, version, updated_at } = document;
  upsert({
    id,
    campaign_id,
    title,
    sheet,
    image_asset_id,
    owner_id,
    owner_name,
    visibility,
    archived,
    version,
    updated_at,
  });
}

export function documentDeleted(id: string): void {
  remove(id);
}

async function load(gameId: string): Promise<void> {
  try {
    setSummaries(sorted((await api.documents(gameId)).documents));
    setLoadFailed(false);
  } catch {
    setLoadFailed(true);
  }
}

/** Keeps the store for `gameId` while the calling component (the game screen) lives. */
export function useGameDocuments(gameId: string): void {
  onSettled(() => {
    setSummaries([]);
    setOpen([]);
    const stop = subscribeGame(gameId, (frame) => {
      switch (frame.type) {
        case "welcome":
          void load(gameId);
          break;
        case "document_changed":
          upsert(frame.data.document);
          break;
        case "document_removed":
          remove(frame.data.document_id);
          break;
        case "document_popup": {
          const { document, seconds } = frame.data;
          if (seconds === null) {
            openDocument(document.id);
          } else {
            topZ += 1;
            setOpen([
              ...open(),
              {
                id: document.id,
                z: topZ,
                editing: false,
                temporary: { document, closesAt: Date.now() + seconds * 1000 },
              },
            ]);
          }
          break;
        }
        case "sheet_changed": {
          const id = frame.data.document_id;
          setSheetChanges({ ...sheetChanges(), [id]: sheetChangeCount(id) + 1 });
          break;
        }
        case "campaign_changed":
          applyCampaign(frame.data.campaign);
          break;
        default:
          break;
      }
    });
    return () => {
      stop();
      setOpen([]);
    };
  });
}
