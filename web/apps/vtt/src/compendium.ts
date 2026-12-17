// Imported compendium sources, from the server (GET /api/v1/compendium/sources).

import type { CompendiumSource } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { api } from "./api";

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
