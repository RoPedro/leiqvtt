import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { findGame } from "../games";
import { DeleteDocumentDialog, mayDelete } from "./DeleteDocumentDialog";

vi.mock("../api", () => ({ api: { deleteDocument: vi.fn() } }));
vi.mock("../auth", () => ({
  // The signed-in user: the GM "John Doe" unless a test says otherwise.
  user: vi.fn(() => ({ id: "gm-1", display_name: "John Doe" })),
}));
vi.mock("../games", () => ({ findGame: vi.fn() }));
vi.mock("../documents", () => ({ documentDeleted: vi.fn() }));

const handout = { id: "d-1", title: "Carta", sheet: null, owner_name: "John Doe" } as const;
const janesPc = { id: "d-2", title: "Jarlaxle", sheet: "pc", owner_name: "Jane Doe" } as const;
const gmNpc = { id: "d-3", title: "Strahd", sheet: "npc", owner_name: null } as const;

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("DeleteDocumentDialog", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let closed: ReturnType<typeof vi.fn<() => void>>;

  beforeEach(() => {
    vi.mocked(api.deleteDocument).mockResolvedValue(undefined);
    closed = vi.fn<() => void>();
    host = document.createElement("div");
    document.body.append(host);
  });

  afterEach(() => {
    dispose?.();
    host.remove();
    vi.clearAllMocks();
  });

  const open = (doc: Parameters<typeof DeleteDocumentDialog>[0]["document"]) => {
    dispose = render(
      () => <DeleteDocumentDialog document={doc} gameId="game-1" onClose={closed} />,
      host,
    );
  };
  const submit = () => host.querySelector<HTMLButtonElement>('button[type="submit"]');
  const nameField = () => host.querySelector<HTMLInputElement>('input[name="confirm_name"]');
  // Solid 2 applies updates on the next microtask: wait before looking.
  const typeName = async (text: string) => {
    const field = nameField();
    if (!field) throw new Error("no name field");
    field.value = text;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await flush();
  };

  it("deletes a handout after the warning, with no name to type", async () => {
    open(handout);
    expect(host.textContent).toContain("não pode ser desfeito");
    expect(nameField()).toBeNull();
    submit()?.click();
    await flush();
    expect(api.deleteDocument).toHaveBeenCalledWith("game-1", "d-1");
    expect(closed).toHaveBeenCalledOnce();
  });

  it("asks for the player's name before deleting their PC", async () => {
    open(janesPc);
    expect(host.textContent).toContain("Jane Doe");
    expect(submit()?.disabled).toBe(true);
    await typeName("John Doe"); // the GM's own name doesn't count
    expect(submit()?.disabled).toBe(true);
    await typeName("jane doe"); // exact name
    expect(submit()?.disabled).toBe(true);
    await typeName("Jane Doe");
    expect(submit()?.disabled).toBe(false);
    submit()?.click();
    await flush();
    expect(api.deleteDocument).toHaveBeenCalledWith("game-1", "d-2");
  });

  it("asks the GM for their own name before deleting a GM sheet", async () => {
    open(gmNpc);
    await typeName("Strahd");
    expect(submit()?.disabled).toBe(true);
    await typeName("John Doe");
    submit()?.click();
    await flush();
    expect(api.deleteDocument).toHaveBeenCalledWith("game-1", "d-3");
  });
});

describe("mayDelete", () => {
  const game = (players_can_delete_sheets: boolean) =>
    vi
      .mocked(findGame)
      .mockReturnValue({ players_can_delete_sheets } as ReturnType<typeof findGame>);
  const mine = { owner_id: "gm-1" } as const;

  it("lets the GM delete anything", () => {
    game(false);
    expect(mayDelete({ owner_id: "p-2", sheet: "pc" }, "gm", "game-1")).toBe(true);
  });

  it("lets players delete their handouts, and their sheet only when allowed", () => {
    game(false);
    expect(mayDelete({ ...mine, sheet: null }, "player", "game-1")).toBe(true);
    expect(mayDelete({ ...mine, sheet: "pc" }, "player", "game-1")).toBe(false);
    game(true);
    expect(mayDelete({ ...mine, sheet: "pc" }, "player", "game-1")).toBe(true);
  });

  it("never lets players delete someone else's documents", () => {
    game(true);
    expect(mayDelete({ owner_id: "p-2", sheet: null }, "player", "game-1")).toBe(false);
    expect(mayDelete({ owner_id: null, sheet: "npc" }, "player", "game-1")).toBe(false);
  });
});
