// A small path router for the app's few pages (docs/TODO.md §5). Redirect rules live in
// `guard`, which every navigation goes through, so pages never redirect while rendering.

import { createSignal } from "solid-js";
import { isAdmin, isSignedIn, user } from "./auth";
import { hasContent } from "./compendium";

export type Route =
  | { name: "auth" }
  | { name: "first-steps" }
  | { name: "games" }
  | { name: "vtt"; gameId: string }
  | { name: "vtt-mockup" }
  | { name: "invite"; token: string }
  | { name: "not-found" };

/** Where a page that needs a signed-in user wanted to go, so sign-in can return there. */
let pendingPath: string | null = null;

function normalize(path: string): string {
  const trimmed = path.replace(/\/+$/, "");
  return trimmed === "" ? "/" : trimmed;
}

/**
 * The first page after signing in (and for `/`). The admin goes to first steps until
 * content exists, then to the games; a player goes straight to their game.
 */
export function homePath(): string {
  const campaignId = user()?.campaign_id;
  if (!isAdmin() && campaignId) return `/vtt/${encodeURIComponent(campaignId)}`;
  return hasContent() ? "/games" : "/first-steps";
}

/** Pages anyone can open without signing in. */
function isPublic(clean: string): boolean {
  return clean === "/auth" || clean.startsWith("/invite/");
}

/** Applies the redirect rules and returns the path to actually show. */
function guard(path: string): string {
  const [pathname] = path.split("?");
  const clean = normalize(pathname ?? "/");
  if (!isSignedIn()) {
    if (isPublic(clean)) return path;
    if (clean !== "/") pendingPath = path;
    return "/auth";
  }
  if (clean === "/" || clean === "/auth") {
    const next = pendingPath ?? homePath();
    pendingPath = null;
    // The saved page still has to pass the rules (a player can't land on /games).
    return next === "/" || next === "/auth" ? homePath() : guard(next);
  }
  // Managing games and content is for the admin.
  if ((clean === "/games" || clean === "/first-steps") && !isAdmin()) return homePath();
  if (clean === "/first-steps" && hasContent()) return "/games";
  return path;
}

export function parseRoute(path: string): Route {
  const clean = normalize(path.split("?")[0] ?? "/");
  if (clean === "/auth") return { name: "auth" };
  if (clean === "/first-steps") return { name: "first-steps" };
  if (clean === "/games") return { name: "games" };
  if (clean === "/vtt-mockup") return { name: "vtt-mockup" };
  const invite = /^\/invite\/([^/]+)$/.exec(clean);
  if (invite?.[1]) return { name: "invite", token: decodeURIComponent(invite[1]) };
  const vtt = /^\/vtt\/([^/]+)$/.exec(clean);
  if (vtt?.[1]) return { name: "vtt", gameId: decodeURIComponent(vtt[1]) };
  return { name: "not-found" };
}

function currentLocation(): string {
  return window.location.pathname + window.location.search;
}

function resolveAndSync(path: string, replace: boolean): string {
  const target = guard(path);
  if (target !== currentLocation()) {
    if (replace) window.history.replaceState(null, "", target);
    else window.history.pushState(null, "", target);
  }
  return target;
}

const [location, setLocation] = createSignal("/");

/** Applies the redirect rules to the page's URL. Call once, after loading what they need. */
export function initRouter(): void {
  setLocation(resolveAndSync(currentLocation(), true));
  window.addEventListener("popstate", () => setLocation(resolveAndSync(currentLocation(), true)));
}

/** The current route, derived from the (already guarded) location. */
export function route(): Route {
  return parseRoute(location());
}

/** Goes to `path` (for example "/games"), applying the redirect rules. */
export function navigate(path: string, options: { replace?: boolean } = {}): void {
  setLocation(resolveAndSync(path, options.replace ?? false));
}
