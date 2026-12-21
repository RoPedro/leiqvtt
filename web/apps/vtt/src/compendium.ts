// Imported compendium sources, from the server (GET /api/v1/compendium/sources).

import type { CompendiumSource } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { api } from "./api";
import { loadBoolean, save } from "./layout/persist";

const [sources, setSources] = createSignal<CompendiumSource[]>([]);
const [loadFailed, setLoadFailed] = createSignal(false);

export { loadFailed, sources };

export function hasContent(): boolean {
  return sources().length > 0;
}

/** Reloads the list. On failure the old list stays and `loadFailed()` turns true. */
export async function loadSources(): Promise<void> {
  try {
    setSources((await api.compendiumSources()).sources);
    setLoadFailed(false);
  } catch {
    setLoadFailed(true);
  }
}

export async function removeSource(id: string): Promise<void> {
  await api.removeCompendiumSource(id);
  await loadSources();
}

// "Show all editions": each person's own choice, saved in this browser. The GM's
// game-wide switch (`compendium_all_editions`) overrides it for everyone.
const ALL_EDITIONS_KEY = "compendium.allEditions";
const [allEditionsChoice, setAllEditionsChoiceSignal] = createSignal(
  loadBoolean(ALL_EDITIONS_KEY, false),
);

export { allEditionsChoice };

export function setAllEditionsChoice(value: boolean): void {
  setAllEditionsChoiceSignal(value);
  save(ALL_EDITIONS_KEY, value);
}
