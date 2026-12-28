import type { Document } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { documentDeleted, documentSaved } from "../documents";
import { DocumentWindow } from "./DocumentWindow";

vi.mock("../api", () => ({ api: { document: vi.fn() } }));
vi.mock("../auth", () => ({ user: () => ({ id: "p-ana", display_name: "Ana" }) }));

// A constant, or Biome takes the prop for an ARIA role.
const PLAYER = "player" as const;

const letter: Document = {
  id: "doc-1",
  campaign_id: "game-1",
  title: "Carta",
  sheet: null,
  image_asset_id: null,
  owner_id: "gm-1",
  owner_name: "Mestre",
  visibility: { type: "hidden" },
  archived: false,
  version: 1,
  updated_at: "2026-12-26T00:00:00.000Z",
  description: "",
  gm_notes: null,
  actor_id: null,
  created_at: "2026-12-26T00:00:00.000Z",
};

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("DocumentWindow", () => {
  let host: HTMLDivElement;
  let dispose: () => void;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });

  afterEach(() => {
    dispose();
    documentDeleted("doc-1");
    host.remove();
    vi.clearAllMocks();
  });

  const hasEdit = () =>
    [...host.querySelectorAll("button")].some((button) => button.textContent === "Editar");

  it("lets a player edit as soon as the GM gives them the open document", async () => {
    vi.mocked(api.document).mockResolvedValue(letter);
    documentSaved(letter);
    dispose = render(
      () => (
        <DocumentWindow
          window={{ id: "doc-1", z: 1, editing: false }}
          gameId="game-1"
          role={PLAYER}
        />
      ),
      host,
    );
    await flush();
    expect(host.textContent).toContain("Carta");
    expect(hasEdit()).toBe(false);

    // The live event updates the list; the version doesn't move.
    const given = { ...letter, owner_id: "p-ana", owner_name: "Ana" };
    vi.mocked(api.document).mockResolvedValue(given);
    documentSaved(given);
    await flush();
    await flush();
    expect(hasEdit()).toBe(true);
  });
});
