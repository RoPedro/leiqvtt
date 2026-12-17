// Jukebox volume model (docs/TODO.md §2): what each user hears is master × local.
//
// - Master volume is set by the GM and shared with the whole table. It will come from the
//   server (jukebox events); until then it is only kept in memory in this tab.
// - Local volume is each user's own level, relative to the master, saved in this browser.

import { createSignal } from "solid-js";

const LOCAL_KEY = "leiqvtt.jukebox.localVolume";
const DEFAULT_MASTER = 0.8;
const DEFAULT_LOCAL = 1;

function clampUnit(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function loadLocal(): number {
  try {
    const raw = localStorage.getItem(LOCAL_KEY);
    const value = Number(raw);
    return raw !== null && Number.isFinite(value) ? clampUnit(value) : DEFAULT_LOCAL;
  } catch {
    return DEFAULT_LOCAL;
  }
}

const [masterVolume, setMasterSignal] = createSignal(DEFAULT_MASTER);
const [localVolume, setLocalSignal] = createSignal(loadLocal());

export { localVolume, masterVolume };

/** GM only. Will send a jukebox command to the server instead of setting it locally. */
export function setMasterVolume(value: number): void {
  setMasterSignal(clampUnit(value));
}

export function setLocalVolume(value: number): void {
  const next = clampUnit(value);
  setLocalSignal(next);
  try {
    localStorage.setItem(LOCAL_KEY, String(next));
  } catch {
    // Not fatal: the level just won't be remembered.
  }
}

/** Gain to apply to playback (0–1), for the audio engine later. */
export function effectiveVolume(): number {
  return masterVolume() * localVolume();
}
