import { ApiRequestError, type Document } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { AssignDocument } from "./AssignDocument";

vi.mock("../api", () => ({ api: { players: vi.fn(), assignDocument: vi.fn() } }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("AssignDocument", () => {
  let host: HTMLDivElement;
  let dispose: () => void;
  let assigned: ReturnType<typeof vi.fn<(updated: Document) => void>>;

  beforeEach(() => {
    vi.mocked(api.players).mockResolvedValue({
      players: [
        { id: "p-ana", display_name: "Ana" },
        { id: "p-bia", display_name: "Bia" },
      ],
    });
    assigned = vi.fn<(updated: Document) => void>();
    host = document.createElement("div");
    document.body.append(host);
  });

  afterEach(() => {
    dispose();
    host.remove();
    vi.clearAllMocks();
  });

  const [owner, setOwner] = createSignal<string | null>(null);
  const open = async (ownerId: string | null) => {
    setOwner(ownerId);
    dispose = render(
      () => (
        <AssignDocument
          document={{ id: "d-1", owner_id: owner() }}
          gameId="game-1"
          onAssigned={assigned}
        />
      ),
      host,
    );
    await flush();
  };
  const select = () => {
    const element = host.querySelector<HTMLSelectElement>('select[name="owner"]');
    if (!element) throw new Error("no owner field");
    return element;
  };
  const choose = async (value: string) => {
    select().value = value;
    select().dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
  };

  it("shows who holds the document: a player, or the GM", async () => {
    await open("p-bia");
    expect(select().selectedOptions[0]?.textContent).toBe("Bia");
    dispose();
    await open("gm-1"); // not a player: the GM
    expect(select().value).toBe("");
  });

  it("follows a change made elsewhere", async () => {
    await open("p-ana");
    setOwner("p-bia");
    await flush();
    expect(select().value).toBe("p-bia");
    setOwner("gm-1");
    await flush();
    expect(select().value).toBe("");
  });

  it("gives it to a player, and back to the GM", async () => {
    const updated = { id: "d-1", owner_id: "p-ana" } as Document;
    vi.mocked(api.assignDocument).mockResolvedValue(updated);
    await open("gm-1");
    await choose("p-ana");
    expect(api.assignDocument).toHaveBeenLastCalledWith("game-1", "d-1", { user_id: "p-ana" });
    expect(assigned).toHaveBeenCalledWith(updated);
    await choose("");
    expect(api.assignDocument).toHaveBeenLastCalledWith("game-1", "d-1", {});
  });

  it("goes back to the current holder when it fails", async () => {
    vi.mocked(api.assignDocument).mockRejectedValue(
      new ApiRequestError(422, "document_assignee_invalid", "no"),
    );
    await open("p-ana");
    await choose("p-bia");
    expect(select().value).toBe("p-ana");
    expect(host.querySelector('[role="alert"]')?.textContent).toContain("não está mais");
    expect(assigned).not.toHaveBeenCalled();
  });
});
