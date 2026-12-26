import type { DocumentSummary } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import type { Role } from "../session";
import { DocumentsTab } from "./DocumentsTab";

const gm: Role = "gm";

vi.mock("../api", () => ({ api: { archiveDocument: vi.fn(), unarchiveDocument: vi.fn() } }));
vi.mock("../auth", () => ({ user: () => ({ id: "gm-1", display_name: "John Doe" }) }));
vi.mock("../games", () => ({ findGame: () => ({ players_can_create_documents: false }) }));

const store = vi.hoisted(() => ({ list: undefined as unknown }));
vi.mock("../documents", async () => {
  const { createSignal } = await import("solid-js");
  const [list, setList] = createSignal<DocumentSummary[]>([]);
  store.list = { list, setList };
  return {
    documents: list,
    documentsLoadFailed: () => false,
    openDocument: vi.fn(),
    // Like the real store: replace the summary.
    documentSaved: (doc: DocumentSummary) =>
      setList(list().map((each) => (each.id === doc.id ? { ...each, ...doc } : each))),
  };
});
const docs = () =>
  store.list as { list: () => DocumentSummary[]; setList: (l: DocumentSummary[]) => void };

const summary = (id: string, title: string, extra: Partial<DocumentSummary>): DocumentSummary => ({
  id,
  campaign_id: "game-1",
  title,
  sheet: null,
  image_asset_id: null,
  owner_id: "gm-1",
  owner_name: "John Doe",
  visibility: { type: "hidden" },
  archived: false,
  version: 1,
  updated_at: "",
  ...extra,
});

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("DocumentsTab", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(async () => {
    localStorage.clear();
    docs().setList([
      summary("pc", "Jarlaxle", { sheet: "pc", owner_id: "p-1", owner_name: "Jane Doe" }),
      summary("npc", "Strahd", { sheet: "npc" }),
      summary("letter", "Carta", {}),
      summary("old", "Mapa antigo", { archived: true }),
    ]);
    // The server answers with the document as it now is.
    const answer = (archived: boolean) => async (_game: string, id: string) =>
      ({
        ...docs()
          .list()
          .find((doc) => doc.id === id),
        archived,
      }) as never;
    vi.mocked(api.archiveDocument).mockImplementation(answer(true));
    vi.mocked(api.unarchiveDocument).mockImplementation(answer(false));
    host = document.createElement("div");
    document.body.append(host);
    dispose = render(() => <DocumentsTab gameId="game-1" role={gm} />, host);
    await flush();
  });

  afterEach(() => {
    dispose?.();
    host.remove();
    vi.clearAllMocks();
  });

  const group = (index: number) => host.querySelectorAll<HTMLElement>(".doc-group")[index];
  const titles = (index: number) =>
    [...(group(index)?.querySelectorAll(".sheet-list__name") ?? [])].map((n) => n.textContent);

  it("shows the new holder when a document changes hands", async () => {
    docs().setList(
      docs()
        .list()
        .map((doc) =>
          doc.id === "npc" ? { ...doc, owner_id: "p-1", owner_name: "Jane Doe" } : doc,
        ),
    );
    await flush();
    expect(group(1)?.textContent).toContain("de Jane Doe");
  });

  it("sorts documents into characters, NPCs, handouts and archived", () => {
    expect([...host.querySelectorAll(".doc-group__title")].map((n) => n.textContent)).toEqual([
      "Personagens",
      "NPCs",
      "Folhetos",
      "Arquivados",
    ]);
    expect([titles(0), titles(1), titles(2), titles(3)]).toEqual([
      ["Jarlaxle"],
      ["Strahd"],
      ["Carta"],
      ["Mapa antigo"],
    ]);
  });

  it("collapses a group from its name and remembers it", async () => {
    const toggle = group(2)?.querySelector<HTMLButtonElement>(".doc-group__toggle");
    toggle?.click();
    await flush();
    expect(toggle?.getAttribute("aria-expanded")).toBe("false");
    expect(group(2)?.classList.contains("doc-group--collapsed")).toBe(true);
    expect(group(2)?.querySelector(".doc-group__body")?.hasAttribute("inert")).toBe(true);
    expect(localStorage.getItem("leiqvtt.layout.documents.collapsed.handouts")).toBe("true");
  });

  it("archives after a heads-up and pumps the Archived count for the archiver", async () => {
    const archivedCount = () => group(3)?.querySelector(".doc-group__toggle .muted");
    expect(group(3)?.querySelector(".doc-group__count--pump")).toBeNull();

    group(2)?.querySelector<HTMLButtonElement>(".doc-row__archive")?.click();
    await flush();
    expect(document.querySelector("dialog")?.textContent).toContain("pasta Arquivados");
    document.querySelector<HTMLFormElement>("dialog form")?.requestSubmit();
    await flush();

    expect(api.archiveDocument).toHaveBeenCalledWith("game-1", "letter");
    expect(titles(3)).toEqual(["Carta", "Mapa antigo"]);
    expect(archivedCount()?.textContent).toBe("(2)");
    expect(group(3)?.querySelector(".doc-group__count--pump")).not.toBeNull();
  });

  it("unarchives straight from the Archived group", async () => {
    group(3)?.querySelector<HTMLButtonElement>(".doc-row__archive")?.click();
    await flush();
    expect(api.unarchiveDocument).toHaveBeenCalledWith("game-1", "old");
    expect(titles(2)).toEqual(["Carta", "Mapa antigo"]);
    expect(titles(3)).toEqual([]);
  });
});
