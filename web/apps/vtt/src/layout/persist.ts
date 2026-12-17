// Layout preferences (panel sizes, collapsed state, open tab) saved per browser.
// These are device-specific UI choices, so they stay in localStorage, not on the server.

const PREFIX = "leiqvtt.layout.";

function read(key: string): string | null {
  try {
    return localStorage.getItem(PREFIX + key);
  } catch {
    return null; // storage disabled (private mode, policies): fall back to defaults
  }
}

export function save(key: string, value: string | number | boolean): void {
  try {
    localStorage.setItem(PREFIX + key, String(value));
  } catch {
    // Not fatal: the layout just won't be remembered.
  }
}

export function loadNumber(key: string, fallback: number, min: number, max: number): number {
  const value = Number(read(key));
  return read(key) !== null && Number.isFinite(value) ? clamp(value, min, max) : fallback;
}

export function loadBoolean(key: string, fallback: boolean): boolean {
  const value = read(key);
  return value === null ? fallback : value === "true";
}

export function loadChoice<T extends string>(key: string, choices: readonly T[], fallback: T): T {
  const value = read(key);
  return choices.find((choice) => choice === value) ?? fallback;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}
