import { ApiRequestError, type Sheet, type SheetActionDefinition } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { ActionEditorWindow, levelDiceText, parseLevelDice } from "./ActionEditorWindow";
import { actionEditors, closeAllActionEditors, openActionEditor } from "./actionEditors";
import { actionTab, showActionTab } from "./sheetStore";

vi.mock("../api", () => ({
  api: {
    getSheet: vi.fn(),
    createSheetAction: vi.fn(),
    updateSheetAction: vi.fn(),
    deleteSheetAction: vi.fn(),
    compendiumSearch: vi.fn(),
    draftSheetAction: vi.fn(),
  },
}));
vi.mock("../documents", () => ({ sheetChangeCount: () => 0, raiseZ: () => 10 }));
vi.mock("../compendium", () => ({ allEditionsChoice: () => false }));

// Texts are in pt-BR, the app's default language.
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const longsword: SheetActionDefinition = {
  kind: "attack",
  name: "Longsword",
  attack: { ability: "str", proficient: true, bonus: 1, crit_threshold: 19 },
  damage: [
    {
      dice: "1d8",
      ability: "str",
      bonus: 1,
      damage_type: "slashing",
      crit_dice: "",
      level_dice: [],
      upcast_dice: "",
    },
  ],
  range: "",
  description: "A sword.",
  source: { kind: "item", key: "longsword|phb" },
};

function sheetWith(definition?: SheetActionDefinition): Sheet {
  return {
    document_id: "doc-1",
    can_edit: true,
    actions: definition ? [{ id: "a1", definition, damage_formulas: [] }] : [],
  } as unknown as Sheet;
}

describe("ActionEditorWindow", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (target: { kind: "attack" | "spell"; actionId?: string }) => {
    openActionEditor({ gameId: "game-1", documentId: "doc-1", ...target });
    await flush();
    const editor = actionEditors()[0];
    if (!editor) throw new Error("no editor");
    dispose = render(() => <ActionEditorWindow editor={editor} />, host);
    await flush();
  };

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    closeAllActionEditors();
    showActionTab("doc-1", "attack");
    vi.mocked(api.getSheet).mockResolvedValue(sheetWith());
  });

  afterEach(() => {
    dispose?.();
    host.remove();
    vi.clearAllMocks();
  });

  const field = <T extends HTMLElement = HTMLInputElement>(name: string) =>
    host.querySelector<T>(`[name="${name}"]`);
  const button = (text: string) =>
    [...host.querySelectorAll("button")].find((b) => b.textContent?.trim() === text);
  const submit = async () => {
    host.querySelector("form")?.requestSubmit();
    await flush();
    await flush();
  };

  it("reads and writes cantrip dice by level", () => {
    const levels = parseLevelDice("5: 2d10, 1: 1d10; junk, 11: 3d10");
    expect(levels).toEqual([
      { level: 1, dice: "1d10" },
      { level: 5, dice: "2d10" },
      { level: 11, dice: "3d10" },
    ]);
    expect(levelDiceText(levels)).toBe("1: 1d10, 5: 2d10, 11: 3d10");
  });

  it("creates a spell, then shows the Spells tab", async () => {
    vi.mocked(api.createSheetAction).mockResolvedValue(sheetWith(longsword));
    await mount({ kind: "spell" });
    expect(host.querySelector(".doc-window__title")?.textContent).toBe("Nova magia");
    (field("name") as HTMLInputElement).value = "Frost Ray";
    (field("damage0_dice") as HTMLInputElement).value = "1d8";
    (field<HTMLSelectElement>("damage0_type") as HTMLSelectElement).value = "cold";
    (field("damage0_levels") as HTMLInputElement).value = "5: 2d8";
    await submit();
    expect(api.createSheetAction).toHaveBeenCalledWith("game-1", "doc-1", {
      kind: "spell",
      name: "Frost Ray",
      attack: { ability: "spellcasting", proficient: true, bonus: 0, crit_threshold: 20 },
      damage: [
        {
          dice: "1d8",
          ability: "none",
          bonus: 0,
          damage_type: "cold",
          crit_dice: "",
          level_dice: [{ level: 5, dice: "2d8" }],
          upcast_dice: "",
        },
      ],
      range: "",
      description: "",
      spell_level: 0,
    });
    expect(actionTab("doc-1")).toBe("spell");
    expect(actionEditors()).toEqual([]);
  });

  it("fills every field from a compendium weapon", async () => {
    vi.mocked(api.compendiumSearch).mockResolvedValue({
      entries: [{ kind: "item", key: "longsword|phb", name: "Longsword", source: "PHB" }],
      more: false,
    });
    vi.mocked(api.draftSheetAction).mockResolvedValue(longsword);
    vi.mocked(api.createSheetAction).mockResolvedValue(sheetWith(longsword));
    await mount({ kind: "attack" });
    const search = host.querySelector<HTMLInputElement>('input[type="search"]');
    if (!search) throw new Error("no search");
    search.value = "longs";
    search.dispatchEvent(new Event("input", { bubbles: true }));
    await wait(300);
    await flush();
    expect(api.compendiumSearch).toHaveBeenCalledWith("game-1", {
      q: "longs",
      kinds: ["item"],
      allEditions: false,
      limit: 8,
    });
    (host.querySelector(".action-editor__result") as HTMLButtonElement).click();
    await flush();
    await flush();
    expect(api.draftSheetAction).toHaveBeenCalledWith("game-1", "doc-1", {
      kind: "item",
      key: "longsword|phb",
      all_editions: false,
    });
    expect(field("name")?.value).toBe("Longsword");
    expect(field("attack_crit")?.value).toBe("19");
    expect(field("damage0_dice")?.value).toBe("1d8");
    await submit();
    expect(vi.mocked(api.createSheetAction).mock.calls[0]?.[2]).toMatchObject({
      name: "Longsword",
      attack: { crit_threshold: 19, bonus: 1 },
      source: { kind: "item", key: "longsword|phb" },
    });
  });

  it("edits an existing attack and deletes it after a confirmation", async () => {
    vi.mocked(api.getSheet).mockResolvedValue(sheetWith(longsword));
    vi.mocked(api.deleteSheetAction).mockResolvedValue(sheetWith());
    await mount({ kind: "attack", actionId: "a1" });
    expect(field("name")?.value).toBe("Longsword");
    expect(host.querySelector<HTMLTextAreaElement>('[name="description"]')?.value).toBe("A sword.");
    button("Excluir")?.click();
    await flush();
    expect(api.deleteSheetAction).not.toHaveBeenCalled();
    expect(host.querySelector(".action-editor__confirm")?.textContent).toContain("Longsword");
    button("Excluir")?.click();
    await flush();
    expect(api.deleteSheetAction).toHaveBeenCalledWith("game-1", "doc-1", "a1");
  });

  it("says what's wrong when the server refuses", async () => {
    vi.mocked(api.createSheetAction).mockRejectedValue(
      new ApiRequestError(422, "sheet_action_invalid", "dice"),
    );
    await mount({ kind: "attack" });
    (field("name") as HTMLInputElement).value = "Broken";
    await submit();
    expect(host.querySelector('[role="alert"]')?.textContent).toContain("fórmula de dados");
    expect(actionEditors()).toHaveLength(1);
  });
});
