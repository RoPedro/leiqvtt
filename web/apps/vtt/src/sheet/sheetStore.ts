// The one place the web app reads, edits and rolls from a character sheet (docs/TODO.md
// §6, "Two sheet front ends, one backend"). Every number comes from the server, which
// computes it with the Rust rules crate; sheet views (the classic sheet now, a
// game-style sheet later) only lay values out and call these functions.

import {
  ApiRequestError,
  type RollVisibility,
  type Sheet,
  type SheetCheck,
  type UpdateSheetRequest,
} from "@leiqvtt/client-sdk";
import { createEffect, createSignal, onSettled } from "solid-js";
import { api } from "../api";
import { sheetChangeCount } from "../documents";

export interface SheetStore {
  /** The sheet, once loaded. */
  sheet: () => Sheet | undefined;
  /** Loading failed (the sheet is gone or unreachable). */
  failed: () => boolean;
  /** The error code of the last edit or roll that failed, until the next one. */
  error: () => string | undefined;
  /** Sends only the changes; the sheet updates with the server's new numbers. */
  update: (changes: UpdateSheetRequest) => Promise<void>;
  /** Rolls a check with the sheet's bonus; the result appears in the chat. */
  roll: (check: SheetCheck, visibility?: RollVisibility) => Promise<void>;
}

function codeOf(error: unknown): string {
  return error instanceof ApiRequestError ? error.code : "network";
}

/** The sheet of document `documentId`, re-read whenever someone else changes it. */
export function useSheet(gameId: string, documentId: string): SheetStore {
  const [sheet, setSheet] = createSignal<Sheet | undefined>();
  const [failed, setFailed] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();

  const load = async () => {
    try {
      setSheet(await api.getSheet(gameId, documentId));
      setFailed(false);
    } catch {
      setFailed(true);
    }
  };

  onSettled(() => {
    void load();
  });
  createEffect(
    () => sheetChangeCount(documentId),
    (count) => {
      if (count > 0) void load();
    },
  );

  return {
    sheet,
    failed,
    error,
    update: async (changes) => {
      setError(undefined);
      try {
        setSheet(await api.updateSheet(gameId, documentId, changes));
      } catch (e) {
        setError(codeOf(e));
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
  };
}
