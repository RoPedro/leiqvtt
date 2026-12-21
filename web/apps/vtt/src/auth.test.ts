import type { Session, User } from "@leiqvtt/client-sdk";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initAuth, startSession } from "./auth";
import { loadSources } from "./compendium";

vi.mock("./api", () => ({ api: { setToken: vi.fn(), me: vi.fn() } }));
vi.mock("./compendium", () => ({ loadSources: vi.fn(async () => {}) }));
vi.mock("./games", () => ({ loadGames: vi.fn(async () => {}) }));

const { api } = await import("./api");

const admin = { id: "u-1", username: "dev", display_name: "dev", role: "admin" } as User;
const player = { ...admin, id: "u-2", role: "player" } as User;
const session = (user: User) => ({ token: "t", user }) as Session;

describe("signing in", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.mocked(loadSources).mockClear();
  });

  it("loads the imported content list for the admin right after signing in", async () => {
    await startSession(session(admin));
    expect(loadSources).toHaveBeenCalledOnce();
  });

  it("loads it when a saved admin session is restored on page load", async () => {
    localStorage.setItem("leiqvtt.session", "t");
    vi.mocked(api.me).mockResolvedValue(admin);
    await initAuth();
    expect(loadSources).toHaveBeenCalledOnce();
  });

  it("doesn't load it for players", async () => {
    await startSession(session(player));
    expect(loadSources).not.toHaveBeenCalled();
  });
});
