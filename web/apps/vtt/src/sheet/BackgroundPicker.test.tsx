import type { CompendiumEntrySummary, SheetFeatures, SheetGrant } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { BackgroundPicker } from "./BackgroundPicker";
import type { FeatureStore } from "./featureStore";
import { missingPicks, ProficienciesBox } from "./ProficienciesBox";

vi.mock("../api", () => ({ api: { compendiumSearch: vi.fn() } }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const SAGE = { key: "sage|phb", name: "Sage", source: "PHB" };
const EMPTY: SheetFeatures = {
  document_id: "doc-1",
  level: 1,
  race_choices: [],
  background_choices: [],
  proficiencies: [],
  features: [],
};
const entry = (name: string): CompendiumEntrySummary => ({
  kind: "background",
  key: `${name.toLowerCase()}|phb`,
  name,
  source: "PHB",
});
const skill = (value: string): SheetGrant => ({ kind: "skill", value });
const feat = (name: string): SheetGrant => ({
  kind: "feat",
  value: `${name.toLowerCase()}|phb`,
  name,
});

function fakeStore(list: SheetFeatures): FeatureStore {
  return {
    gameId: "game-1",
    documentId: "doc-1",
    list: () => list,
    error: () => undefined,
    setClass: vi.fn(async () => {}),
    setRace: vi.fn(async () => {}),
    setBackground: vi.fn(async () => {}),
    update: vi.fn(async () => {}),
    share: vi.fn(async () => {}),
    open: vi.fn(),
  };
}

describe("background on the sheet", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });
  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const choose = (select: HTMLSelectElement | null | undefined, value: string) => {
    if (!select) throw new Error("no such choice");
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  };

  it("lists every page of backgrounds and picks one", async () => {
    vi.mocked(api.compendiumSearch)
      .mockResolvedValueOnce({ entries: [entry("Acolyte")], more: true })
      .mockResolvedValueOnce({ entries: [entry("Sage")], more: false });
    const store = fakeStore(EMPTY);
    dispose = render(() => <BackgroundPicker features={store} canEdit />, host);
    await flush();
    await flush();
    const select = host.querySelector("select");
    expect([...(select?.options ?? [])].map((o) => o.textContent)).toEqual([
      "Nenhum",
      "Acolyte (PHB)",
      "Sage (PHB)",
    ]);
    expect(api.compendiumSearch).toHaveBeenLastCalledWith(
      "game-1",
      expect.objectContaining({ kinds: ["background"], byBook: true, offset: 1 }),
    );
    choose(select, "sage|phb");
    expect(store.setBackground).toHaveBeenLastCalledWith("sage|phb");
  });

  it("offers its choices beneath the race's, and sends only its own", async () => {
    const list: SheetFeatures = {
      ...EMPTY,
      background: SAGE,
      race_choices: [{ count: 1, options: [skill("nature")], picked: [] }],
      background_choices: [
        { count: 1, options: [skill("arcana"), skill("history")], picked: [skill("arcana")] },
        { count: 1, options: [feat("Lucky"), feat("Alert")], picked: [] },
      ],
    };
    expect(missingPicks(list)).toBe(2);
    const store = fakeStore(list);
    dispose = render(() => <ProficienciesBox features={store} canEdit />, host);
    await flush();
    const sets = [...host.querySelectorAll("fieldset")];
    expect(sets.map((set) => set.querySelector("legend")?.textContent)).toEqual([
      "Escolhas da raça",
      "Escolhas do antecedente",
    ]);
    const [, feats] = sets[1]?.querySelectorAll("select") ?? [];
    expect([...(feats?.options ?? [])].map((o) => o.textContent)).toEqual([
      "Escolher…",
      "Lucky",
      "Alert",
    ]);
    choose(feats, "feat:lucky|phb");
    expect(store.setBackground).toHaveBeenLastCalledWith("sage|phb", [
      skill("arcana"),
      feat("Lucky"),
    ]);
    expect(store.setRace).not.toHaveBeenCalled();
  });
});
