// The signed-in user (docs/TODO.md §7). The session token is kept in this browser's
// localStorage and sent as `Authorization: Bearer` (AGENTS.md rule 2: no cookies).

import type { LoginResponse, Session, User } from "@leiqvtt/client-sdk";
import { ApiRequestError } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { api } from "./api";
import { loadSources } from "./compendium";
import { loadGames } from "./games";

const TOKEN_KEY = "leiqvtt.session";

const [user, setUser] = createSignal<User | null>(null);
let currentToken: string | undefined;

export { user };

export function isSignedIn(): boolean {
  return user() !== null;
}

/** The admin runs the server and is the GM of every game. */
export function isAdmin(): boolean {
  return user()?.role === "admin";
}

export function sessionToken(): string | undefined {
  return currentToken;
}

function storeToken(token: string | undefined): void {
  currentToken = token;
  api.setToken(token);
  try {
    if (token) localStorage.setItem(TOKEN_KEY, token);
    else localStorage.removeItem(TOKEN_KEY);
  } catch {
    // Storage disabled: the session lasts until the tab closes.
  }
}

/**
 * What the pages need once `signedIn` is signed in. It takes the user rather than reading
 * `isAdmin()`: right after `setUser`, the signal still holds the old value until the next
 * tick (AGENTS.md, Solid 2 traps).
 */
async function loadUserData(signedIn: User): Promise<void> {
  await Promise.all([loadGames(), signedIn.role === "admin" ? loadSources() : Promise.resolve()]);
}

/** Restores the saved session, if it is still valid. Call once at startup. */
export async function initAuth(): Promise<void> {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(TOKEN_KEY);
  } catch {
    saved = null;
  }
  if (!saved) return;
  storeToken(saved);
  try {
    const me = await api.me();
    setUser(me);
    await loadUserData(me);
  } catch (error) {
    // Expired or revoked: forget it. A network error keeps it for the next load.
    if (error instanceof ApiRequestError && error.status === 401) storeToken(undefined);
    setUser(null);
  }
}

export async function startSession(session: Session): Promise<void> {
  storeToken(session.token);
  setUser(session.user);
  await loadUserData(session.user);
}

/** Signs in; with `choose_game` the caller asks which game and calls again. */
export async function signIn(
  username: string,
  password: string,
  campaignId?: string,
): Promise<LoginResponse> {
  const response = await api.login({
    username,
    password,
    ...(campaignId ? { campaign_id: campaignId } : {}),
  });
  if (response.type === "signed_in") await startSession(response.data);
  return response;
}

export async function signOut(): Promise<void> {
  await api.logout().catch(() => undefined); // signed out locally either way
  storeToken(undefined);
  setUser(null);
}

/** After a profile change. */
export function replaceUser(next: User): void {
  setUser(next);
}
