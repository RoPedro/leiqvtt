// A sheet's class, race, background and features, shared by every sheet front end like sheetStore.ts. The
// server decides what each of them gives; this only reads and sends changes.

import {
  ApiRequestError,
  type SheetFeatureRef,
  type SheetFeatures,
  type SheetGrant,
  type UpdateSheetFeatureRequest,
} from "@leiqvtt/client-sdk";
import { createEffect, createSignal } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { sheetChangeCount } from "../documents";
import { openEntryWindow } from "./entryWindows";
import { featureOrigin } from "./featureText";
import { reloadSheet } from "./sheetStore";

/** "origin": what the race and the background give. */
export type FeatureTab = "class" | "origin";

// Which tab each sheet's features column shows, kept while the page is open like the
// actions box's (sheetStore.ts).
const [featureTabs, setFeatureTabs] = createSignal<Record<string, FeatureTab>>({});

export function featureTab(documentId: string): FeatureTab {
  return featureTabs()[documentId] ?? "class";
}

export function showFeatureTab(documentId: string, tab: FeatureTab): void {
  setFeatureTabs({ ...featureTabs(), [documentId]: tab });
}

export interface FeatureStore {
  gameId: string;
  documentId: string;
  /** The class and features, once loaded. */
  list: () => SheetFeatures | undefined;
  /** The error code of the last request that failed, until the next one. */
  error: () => string | undefined;
  /** Picks the class and subclass (none to remove them). */
  setClass: (classKey?: string, subclassKey?: string) => Promise<void>;
  /** Picks the race and subrace (none to remove them). Without `picks`, those that still
   *  fit are kept. */
  setRace: (raceKey?: string, subraceKey?: string, picks?: SheetGrant[]) => Promise<void>;
  /** Picks the background (none to remove it); `picks` as in `setRace`. */
  setBackground: (backgroundKey?: string, picks?: SheetGrant[]) => Promise<void>;
  update: (change: UpdateSheetFeatureRequest) => Promise<void>;
  /** Shows the feature, with its description, in the chat. */
  share: (feature: SheetFeatureRef) => Promise<void>;
  /** Opens the full description in a window. */
  open: (feature: SheetFeatureRef, title: string) => void;
}

/** `level` is the sheet's: the features follow it. */
export function useSheetFeatures(
  gameId: string,
  documentId: string,
  level: () => number | undefined,
): FeatureStore {
  const [list, setList] = createSignal<SheetFeatures | undefined>();
  const [error, setError] = createSignal<string | undefined>();

  // Only the newest answer counts: a slow one must not undo a later change.
  let request = 0;
  const run = async (action: () => Promise<SheetFeatures>): Promise<boolean> => {
    const mine = ++request;
    setError(undefined);
    try {
      const loaded = await action();
      if (mine === request) setList(loaded);
      return true;
    } catch (e) {
      if (mine === request) setError(e instanceof ApiRequestError ? e.code : "network");
      return false;
    }
  };

  createEffect(
    () => [level(), sheetChangeCount(documentId)] as const,
    ([current]) => {
      if (current !== undefined) void run(() => api.sheetFeatures(gameId, documentId));
    },
  );

  return {
    gameId,
    documentId,
    list,
    error,
    setClass: async (classKey, subclassKey) => {
      const changed = await run(() =>
        api.setSheetClass(gameId, documentId, {
          ...(classKey ? { class_key: classKey } : {}),
          ...(classKey && subclassKey ? { subclass_key: subclassKey } : {}),
          all_editions: allEditionsChoice(),
        }),
      );
      // The class also changed the saving throws. The live update brings them too, so
      // failing here is fine.
      if (changed) await reloadSheet(gameId, documentId).catch(() => {});
    },
    setRace: async (raceKey, subraceKey, picks) => {
      const changed = await run(() =>
        api.setSheetRace(gameId, documentId, {
          ...(raceKey ? { race_key: raceKey } : {}),
          ...(raceKey && subraceKey ? { subrace_key: subraceKey } : {}),
          ...(raceKey && picks ? { picks } : {}),
          all_editions: allEditionsChoice(),
        }),
      );
      // The race also changed the skills; as above, failing here is fine.
      if (changed) await reloadSheet(gameId, documentId).catch(() => {});
    },
    setBackground: async (backgroundKey, picks) => {
      const changed = await run(() =>
        api.setSheetBackground(gameId, documentId, {
          ...(backgroundKey ? { background_key: backgroundKey } : {}),
          ...(backgroundKey && picks ? { picks } : {}),
          all_editions: allEditionsChoice(),
        }),
      );
      if (changed) await reloadSheet(gameId, documentId).catch(() => {});
    },
    update: async (change) => {
      await run(() =>
        api.updateSheetFeature(gameId, documentId, {
          ...change,
          all_editions: allEditionsChoice(),
        }),
      );
    },
    share: async ({ kind, key }) => {
      setError(undefined);
      try {
        await api.shareSheetFeature(gameId, documentId, { kind, key });
      } catch (e) {
        setError(e instanceof ApiRequestError ? e.code : "network");
      }
    },
    open: ({ kind, key }, title) =>
      openEntryWindow({
        key: `${documentId}:${kind}:${key}`,
        gameId,
        title,
        load: async () => {
          const text = await api.sheetFeatureText(
            gameId,
            documentId,
            { kind, key },
            allEditionsChoice(),
          );
          return {
            title: text.feature.name,
            meta: featureOrigin(text.feature),
            entries: text.parts,
          };
        },
      }),
  };
}
