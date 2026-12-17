// The current user's role in the campaign. Comes from the server after login (M1);
// for now the mockup picks it from the URL: /vtt-mockup?role=player shows the player view.

export type Role = "gm" | "player";

export function mockupRole(): Role {
  return new URLSearchParams(window.location.search).get("role") === "player" ? "player" : "gm";
}
