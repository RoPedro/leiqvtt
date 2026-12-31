// The one place the web app reads, edits and rolls from a character sheet (docs/TODO.md
// §6, "Two sheet front ends, one backend"). Every number comes from the server, which
// computes it with the Rust rules crate; sheet views (the classic sheet now, a
// game-style sheet later) only lay values out and call these functions.

import {
  ApiRequestError,
  type RollVisibility,
  type Sheet,
  type SheetAction,
  type SheetActionDefinition,
  type SheetActionKind,
  type SheetCheck,
  type UpdateSheetRequest,
} from "@leiqvtt/client-sdk";
import { createEffect, createSignal, onSettled } from "solid-js";
import { api } from "../api";
import { sheetChangeCount } from "../documents";

export interface SheetStore {
  gameId: string;
  documentId: string;
  /** The sheet, once loaded. */
  sheet: () => Sheet | undefined;
  /** Loading failed (the sheet is gone or unreachable). */
  failed: () => boolean;
  /** The error code of the last edit or roll that failed, until the next one. */
  error: () => string | undefined;
  /** Sends only the changes; the sheet updates with the server's new numbers.
   *  Whether they were accepted; if not, `error` says why. */
  update: (changes: UpdateSheetRequest) => Promise<boolean>;
  /** Rolls a check with the sheet's bonus; the result appears in the chat. */
  roll: (check: SheetCheck, visibility?: RollVisibility) => Promise<void>;
  /** Rolls an attack or spell (at `slotLevel` for a leveled spell); the card goes to the chat. */
  rollAction: (actionId: string, slotLevel?: number) => Promise<void>;
}

// Sheets open on screen, so a save from an editor window shows at once (the live
// `sheet_changed` frame follows, too).
const openSheets = new Map<string, Set<(sheet: Sheet) => void>>();

function sheetSaved(sheet: Sheet): void {
  for (const show of openSheets.get(sheet.document_id) ?? []) show(sheet);
}

/** Re-reads a sheet shown on screen after something else changed it (its class). */
export async function reloadSheet(gameId: string, documentId: string): Promise<void> {
  if (openSheets.get(documentId)?.size) sheetSaved(await api.getSheet(gameId, documentId));
}

// Which tab (Attacks or Spells) each sheet's actions box shows. Kept here so saving a
// new spell from its editor window can switch the box to Spells.
const [actionTabs, setActionTabs] = createSignal<Record<string, SheetActionKind>>({});

export function actionTab(documentId: string): SheetActionKind {
  return actionTabs()[documentId] ?? "attack";
}

export function showActionTab(documentId: string, kind: SheetActionKind): void {
  setActionTabs({ ...actionTabs(), [documentId]: kind });
}

/**
 * Saves an attack or spell: creates it when `actionId` is missing. Returns the saved
 * action; throws the API error so the editor can say what's wrong.
 */
export async function saveAction(
  gameId: string,
  documentId: string,
  actionId: string | undefined,
  definition: SheetActionDefinition,
): Promise<SheetAction | undefined> {
  const sheet =
    actionId === undefined
      ? await api.createSheetAction(gameId, documentId, definition)
      : await api.updateSheetAction(gameId, documentId, actionId, definition);
  sheetSaved(sheet);
  showActionTab(documentId, definition.kind);
  return actionId === undefined
    ? sheet.actions[sheet.actions.length - 1]
    : sheet.actions.find((action) => action.id === actionId);
}

export async function deleteAction(
  gameId: string,
  documentId: string,
  actionId: string,
): Promise<void> {
  sheetSaved(await api.deleteSheetAction(gameId, documentId, actionId));
}

/** Rolls the damage of an attack card in the chat (its "Roll damage" button). */
export async function rollActionDamage(
  gameId: string,
  documentId: string,
  actionId: string,
  chatEntryId: string,
): Promise<void> {
  await api.rollSheetAction(gameId, documentId, actionId, { damage_for: chatEntryId });
}

function codeOf(error: unknown): string {
  return error instanceof ApiRequestError ? error.code : "network";
}

/** The sheet of document `documentId`, re-read whenever someone else changes it. */
export function useSheet(gameId: string, documentId: string): SheetStore {
  const [sheet, setSheet] = createSignal<Sheet | undefined>();
  const [failed, setFailed] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();

  // A save's answer and the re-reads that live updates start arrive in any order: never
  // go back to an older sheet.
  const show = (answer: Sheet) =>
    setSheet((shown) => (shown && shown.version > answer.version ? shown : answer));

  const load = async () => {
    try {
      show(await api.getSheet(gameId, documentId));
      setFailed(false);
    } catch {
      setFailed(true);
    }
  };

  onSettled(() => {
    void load();
    const shown = openSheets.get(documentId) ?? new Set<(sheet: Sheet) => void>();
    shown.add(show);
    openSheets.set(documentId, shown);
    return () => {
      shown.delete(show);
    };
  });
  createEffect(
    () => sheetChangeCount(documentId),
    (count) => {
      if (count > 0) void load();
    },
  );

  return {
    gameId,
    documentId,
    sheet,
    failed,
    error,
    update: async (changes) => {
      setError(undefined);
      try {
        show(await api.updateSheet(gameId, documentId, changes));
        return true;
      } catch (e) {
        setError(codeOf(e));
        return false;
      }
    },
    roll: async (check, visibility) => {
      setError(undefined);
      try {
        await api.rollFromSheet(gameId, documentId, {
          check,
          ...(visibility === undefined ? {} : { visibility }),
        });
      } catch (e) {
        setError(codeOf(e));
      }
    },
    rollAction: async (actionId, slotLevel) => {
      setError(undefined);
      try {
        await api.rollSheetAction(
          gameId,
          documentId,
          actionId,
          slotLevel === undefined ? {} : { slot_level: slotLevel },
        );
      } catch (e) {
        setError(codeOf(e));
      }
    },
  };
}
