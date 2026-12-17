// A small path router for the app's few pages (docs/TODO.md §5). Redirect rules live in
// `guard`, which every navigation goes through, so pages never redirect while rendering.

import { createSignal } from "solid-js";
import { hasContent } from "./compendium";
import { isSignedIn } from "./mock/auth";

export type Route =
  | { name: "auth" }
  | { name: "first-steps" }
  | { name: "games" }
  | { name: "vtt"; gameId: string }
  | { name: "vtt-mockup" }
  | { name: "not-found" };

/** Where a page that needs a signed-in user wanted to go, so sign-in can return there. */
let pendingPath: string | null = null;

function normalize(path: string): string {
  const trimmed = path.replace(/\/+$/, "");
  return trimmed === "" ? "/" : trimmed;
}

/** The first page after signing in (and for `/`): first steps until content exists. */
export function homePath(): string {
  return hasContent() ? "/games" : "/first-steps";
}

/** Applies the redirect rules and returns the path to actually show. */
function guard(path: string): string {
  const [pathname] = path.split("?");
  const clean = normalize(pathname ?? "/");
  if (!isSignedIn()) {
    if (clean !== "/auth" && clean !== "/") pendingPath = path;
    return "/auth";
  }
  if (clean === "/" || clean === "/auth") {
    const next = pendingPath ?? homePath();
    pendingPath = null;
    return next;
  }
  if (clean === "/first-steps" && hasContent()) return "/games";
  return path;
}

export function parseRoute(path: string): Route {
  const clean = normalize(path.split("?")[0] ?? "/");
  if (clean === "/auth") return { name: "auth" };
  if (clean === "/first-steps") return { name: "first-steps" };
  if (clean === "/games") return { name: "games" };
  if (clean === "/vtt-mockup") return { name: "vtt-mockup" };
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
