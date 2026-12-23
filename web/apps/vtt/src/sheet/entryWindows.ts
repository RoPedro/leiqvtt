// Windows showing a feature's description (or a compendium entry linked from one). They
// float over the game like document windows and share their stacking order.

import type { CompendiumEntry } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { raiseZ } from "../documents";

/** What a reading window shows: a title, a line under it, and the entries' text. */
export interface EntryPage {
  title: string;
  meta: string;
  entries: CompendiumEntry[];
}

export interface OpenEntry {
  /** What it was opened for; opening the same again brings it to the front. */
  key: string;
  gameId: string;
  title: string;
  load: () => Promise<EntryPage>;
  z: number;
}

const [windows, setWindows] = createSignal<OpenEntry[]>([]);

export { windows as entryWindows };

export function openEntryWindow(target: Omit<OpenEntry, "z">): void {
  const z = raiseZ();
  const existing = windows().find((each) => each.key === target.key);
  setWindows(
    existing
      ? windows().map((each) => (each === existing ? { ...each, z } : each))
      : [...windows(), { ...target, z }],
  );
}

export function closeEntryWindow(key: string): void {
  setWindows(windows().filter((each) => each.key !== key));
}

export function focusEntryWindow(key: string): void {
  const z = raiseZ();
  setWindows(windows().map((each) => (each.key === key ? { ...each, z } : each)));
}

/** Closes every reading window (leaving the game). */
export function closeAllEntryWindows(): void {
  setWindows([]);
}
