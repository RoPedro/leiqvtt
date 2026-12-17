// Mock persistence for the GUI flow prototype (docs/TODO.md §5). Everything under
// src/mock/ is temporary: it stands in for the /api/v1 endpoints that M1 adds, and its
// types are local stand-ins, not wire types (those will live in crates/protocol).

const PREFIX = "leiqvtt.mock.";

export function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(PREFIX + key);
    return raw === null ? fallback : (JSON.parse(raw) as T);
  } catch {
    return fallback; // storage disabled or corrupted: start empty
  }
}

export function saveJson(key: string, value: unknown): void {
  try {
    if (value === null) localStorage.removeItem(PREFIX + key);
    else localStorage.setItem(PREFIX + key, JSON.stringify(value));
  } catch {
    // Not fatal for a mock: the data just isn't remembered.
  }
}
