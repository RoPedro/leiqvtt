import { createSignal } from "solid-js";
import { loadJson, saveJson } from "./storage";

// MOCK: hard-coded `dev` / `dev`, checked in the browser, no hashing and no server.
// Replaced in M1 by invite + password login against /api/v1 with a bearer token
// (ARCHITECTURE.md §6). Never ship this as real authentication.
const MOCK_USERNAME = "dev";
const MOCK_PASSWORD = "dev";

const [user, setUser] = createSignal<string | null>(loadJson<string | null>("user", null));

export { user };

export function isSignedIn(): boolean {
  return user() !== null;
}

export function signIn(username: string, password: string): boolean {
  if (username !== MOCK_USERNAME || password !== MOCK_PASSWORD) return false;
  setUser(username);
  saveJson("user", username);
  return true;
}

export function signOut(): void {
  setUser(null);
  saveJson("user", null);
}
