import { ApiRequestError } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { findGame } from "../games";
import type { Role } from "../session";
import { NewDocumentMenu } from "./NewDocumentMenu";

vi.mock("../api", () => ({ api: { createDocument: vi.fn() } }));
vi.mock("../games", () => ({ findGame: vi.fn() }));
vi.mock("../documents", () => ({ documentSaved: vi.fn(), openDocument: vi.fn() }));

// The game's "Players can create documents" setting, live like campaign_changed makes it.
const [allowed, setAllowed] = createSignal(false);
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("NewDocumentMenu", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    setAllowed(false);
    vi.mocked(findGame).mockImplementation(
      () => ({ players_can_create_documents: allowed() }) as ReturnType<typeof findGame>,
    );
    vi.mocked(api.createDocument).mockResolvedValue({ id: "new" } as Awaited<
      ReturnType<typeof api.createDocument>
    >);
    host = document.createElement("div");
    document.body.append(host);
  });

  afterEach(() => {
    dispose?.();
    host.remove();
    vi.clearAllMocks();
  });

  const show = async (role: Role) => {
    dispose = render(() => <NewDocumentMenu role={role} gameId="game-1" />, host);
    await flush();
  };
  const button = () => host.querySelector<HTMLButtonElement>(".new-doc__button");
  const items = () => [...host.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
  const hover = async () => {
    host.querySelector(".new-doc")?.dispatchEvent(new MouseEvent("mouseenter"));
    await flush();
  };
  const submitTitle = async (title: string) => {
    const field = document.querySelector<HTMLInputElement>('input[name="title"]');
    if (!field) throw new Error("no title field");
    field.value = title;
    document.querySelector<HTMLFormElement>("dialog form")?.requestSubmit();
    await flush();
  };

  it("offers the GM all three kinds on hover and creates an NPC sheet", async () => {
    await show("gm");
    await hover();
    expect(items().map((item) => item.textContent)).toEqual([
      "Documento",
      "Ficha de personagem",
      "Ficha de NPC",
    ]);
    expect(items().some((item) => item.getAttribute("aria-disabled") === "true")).toBe(false);
    items()[2]?.click();
    await flush();
    await submitTitle("Strahd");
    expect(api.createDocument).toHaveBeenCalledWith("game-1", { title: "Strahd", sheet: "npc" });
  });

  it("locks the button for players until the GM allows it, without a reload", async () => {
    await show("player");
    expect(button()?.getAttribute("aria-disabled")).toBe("true");
    expect(button()?.title).toContain("bloqueada pelo mestre");
    await hover();
    expect(items()).toHaveLength(0);

    setAllowed(true); // the GM flips the setting; the live update reaches the store
    await flush();
    expect(button()?.getAttribute("aria-disabled")).toBeNull();
    await hover();
    // Players get documents; sheets stay the GM's.
    expect(items().map((item) => item.getAttribute("aria-disabled"))).toEqual([
      null,
      "true",
      "true",
    ]);

    setAllowed(false);
    await flush();
    expect(button()?.getAttribute("aria-disabled")).toBe("true");
  });

  it("explains it when the GM locks creation while the player is creating", async () => {
    setAllowed(true);
    await show("player");
    await hover();
    items()[0]?.click();
    await flush();
    vi.mocked(api.createDocument).mockRejectedValue(
      new ApiRequestError(403, "document_creation_disabled", "locked"),
    );
    await submitTitle("Diário");
    expect(document.querySelector('[role="alert"]')?.textContent).toContain(
      "acabou de bloquear a criação",
    );
  });
});
