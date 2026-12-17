// Animation preference (ARCHITECTURE.md §10.4). Applied as `data-motion` on <html>;
// styles.css turns every transition and animation off for `data-motion="off"`.
//
// Until the user chooses, it follows the system setting (`prefers-reduced-motion`, which
// browsers take from e.g. Windows "Animation effects"). An explicit choice is saved in this
// browser and wins over the system setting.

import { createSignal } from "solid-js";

type Motion = "full" | "off";

const STORAGE_KEY = "leiqvtt.motion";
const systemQuery = window.matchMedia("(prefers-reduced-motion: reduce)");

function storedChoice(): Motion | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "full" || value === "off" ? value : null;
  } catch {
    return null;
  }
}

function systemMotion(): Motion {
  return systemQuery.matches ? "off" : "full";
}

const [motion, setMotionSignal] = createSignal<Motion>(storedChoice() ?? systemMotion());

function apply(value: Motion): void {
  document.documentElement.dataset.motion = value;
}

/** Call once at startup: applies the preference and follows system changes until a choice. */
export function initMotion(): void {
  apply(storedChoice() ?? systemMotion());
  systemQuery.addEventListener("change", () => {
    if (storedChoice() !== null) return;
    const value = systemMotion();
    apply(value);
    setMotionSignal(value);
  });
}

/** Whether animations are disabled, for the settings checkbox. */
export function animationsDisabled(): boolean {
  return motion() === "off";
}

export function setAnimationsDisabled(disabled: boolean): void {
  const value: Motion = disabled ? "off" : "full";
  try {
    localStorage.setItem(STORAGE_KEY, value);
  } catch {
    // Not fatal: the choice just won't be remembered.
  }
  apply(value);
  setMotionSignal(value);
}
