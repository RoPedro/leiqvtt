// The current user's role in the game screen: the admin is the GM of every game.
// The layout mockup can preview the player view with /vtt-mockup?role=player.

import { isAdmin } from "./auth";

export type Role = "gm" | "player";

export function currentRole(): Role {
  if (window.location.pathname.startsWith("/vtt-mockup")) {
    return new URLSearchParams(window.location.search).get("role") === "player" ? "player" : "gm";
  }
  return isAdmin() ? "gm" : "player";
}
