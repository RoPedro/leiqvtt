import type { SheetFeatures, SheetGrant } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import type { FeatureStore } from "./featureStore";
import { missingPicks, ProficienciesBox } from "./ProficienciesBox";
import { RacePicker } from "./RacePicker";

vi.mock("../api", () => ({ api: { compendiumRaces: vi.fn() } }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const EMPTY: SheetFeatures = {
  document_id: "doc-1",
  level: 1,
  race_choices: [],
  background_choices: [],
  proficiencies: [],
  features: [],
};
const ELF = { key: "elf|phb", name: "Elf", source: "PHB" };
const HIGH = { key: "elf (high)|phb", name: "High", source: "PHB" };
const RACES = {
  races: [
    { key: "dhampir|vrgr", name: "Dhampir", source: "VRGtR", subraces: [] },
    { ...ELF, subraces: [{ kind: "race", ...HIGH }] },
  ],
};

const skill = (value: string): SheetGrant => ({ kind: "skill", value });
const tool = (value: string): SheetGrant => ({ kind: "tool", value });

function fakeStore(initial: SheetFeatures) {
  const [list, setList] = createSignal(initial);
  const store: FeatureStore = {
    gameId: "game-1",
    documentId: "doc-1",
    list,
    error: () => undefined,
    setClass: vi.fn(async () => {}),
    setRace: vi.fn(async () => {}),
    setBackground: vi.fn(async () => {}),
    update: vi.fn(async () => {}),
    share: vi.fn(async () => {}),
    open: vi.fn(),
  };
  return { store, setList };
}

describe("race on the sheet", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    vi.mocked(api.compendiumRaces).mockResolvedValue(RACES);
  });
  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const selects = () => [...host.querySelectorAll("select")];
  const options = (select: HTMLSelectElement | undefined) =>
    [...(select?.options ?? [])].map((o) => o.textContent);
  const choose = (select: HTMLSelectElement | undefined, value: string) => {
    if (!select) throw new Error("no such choice");
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  };

  it("lists races with their source, and subraces once one is picked", async () => {
    const { store, setList } = fakeStore(EMPTY);
    dispose = render(() => <RacePicker features={store} canEdit />, host);
    await flush();
    expect(selects()[1]?.disabled).toBe(true);
    expect(options(selects()[1])).toEqual(["Nenhuma opção de sub-raça"]);
    expect(options(selects()[0])).toEqual(["Nenhuma", "Dhampir (VRGtR)", "Elf (PHB)"]);
    choose(selects()[0], "elf|phb");
    expect(store.setRace).toHaveBeenLastCalledWith("elf|phb");

    setList({ ...EMPTY, race: ELF });
    await flush();
    expect(selects()[1]?.disabled).toBe(false);
    expect(options(selects()[1])).toEqual(["Nenhuma", "High (PHB)"]);
    choose(selects()[1], HIGH.key);
    expect(store.setRace).toHaveBeenLastCalledWith("elf|phb", HIGH.key);

    // A race without subraces says so, in the same place.
    setList({ ...EMPTY, race: { key: "dhampir|vrgr", name: "Dhampir", source: "VRGtR" } });
    await flush();
    expect(selects()[1]?.disabled).toBe(true);
    expect(options(selects()[1])).toEqual(["Nenhuma opção de sub-raça"]);
  });

  it("lists proficiencies by kind, translated, with where they come from", async () => {
    const { store } = fakeStore({
      ...EMPTY,
      proficiencies: [
        { kind: "armor", value: "light", origin: "Elf" },
        { kind: "weapon", value: "longsword", origin: "Elf" },
        { kind: "weapon", value: "simple", origin: "Fighter" },
        { kind: "language", value: "deep speech", origin: "Elf" },
      ],
    });
    dispose = render(() => <ProficienciesBox features={store} canEdit />, host);
    await flush();
    expect([...host.querySelectorAll("dt")].map((e) => e.textContent)).toEqual([
      "Armaduras",
      "Armas",
      "Idiomas",
    ]);
    const values = [...host.querySelectorAll<HTMLElement>("li")];
    expect(values.map((e) => e.textContent)).toEqual([
      "Leves",
      "Longsword",
      "Simples",
      "Dialeto Subterrâneo",
    ]);
    expect(values[2]?.title).toBe("De: Fighter");
    expect(selects()).toHaveLength(0);
  });

  it("offers the race's choices and sends every pick", async () => {
    const list: SheetFeatures = {
      ...EMPTY,
      race: ELF,
      subrace: HIGH,
      race_choices: [
        {
          count: 2,
          options: [skill("arcana"), skill("history"), skill("nature")],
          picked: [skill("history")],
        },
        { count: 1, options: [tool("smith's tools")], picked: [] },
      ],
    };
    expect(missingPicks(list)).toBe(2);
    const { store, setList } = fakeStore(list);
    dispose = render(() => <ProficienciesBox features={store} canEdit />, host);
    await flush();
    const [first, second, third] = selects();
    expect(first?.value).toBe("skill:history");
    expect(options(second)).toEqual(["Escolher…", "Arcanismo", "Natureza"]);

    choose(second, "skill:arcana");
    expect(store.setRace).toHaveBeenLastCalledWith("elf|phb", HIGH.key, [
      skill("history"),
      skill("arcana"),
    ]);
    choose(third, "tool:smith's tools");
    expect(store.setRace).toHaveBeenLastCalledWith("elf|phb", HIGH.key, [
      skill("history"),
      tool("smith's tools"),
    ]);
    choose(first, "");
    expect(store.setRace).toHaveBeenLastCalledWith("elf|phb", HIGH.key, []);

    // The answer updates the fields in place, so the one in use keeps the focus.
    const [choice, other] = list.race_choices;
    if (!choice || !other) throw new Error("two choices");
    second?.focus();
    setList({
      ...list,
      race_choices: [{ ...choice, picked: [skill("history"), skill("arcana")] }, other],
    });
    await flush();
    expect(selects()[1]).toBe(second);
    expect(document.activeElement).toBe(second);
    expect(second?.value).toBe("skill:arcana");
    expect(options(first)).toEqual(["Escolher…", "História", "Natureza"]);
  });

  it("only shows viewers the result", async () => {
    const { store } = fakeStore({
      ...EMPTY,
      race: ELF,
      race_choices: [{ count: 1, options: [skill("arcana")], picked: [] }],
    });
    dispose = render(
      () => (
        <>
          <RacePicker features={store} canEdit={false} />
          <ProficienciesBox features={store} canEdit={false} />
        </>
      ),
      host,
    );
    await flush();
    // Race and subrace, and no choices to make.
    expect(selects()).toHaveLength(2);
    expect(selects().every((select) => select.disabled)).toBe(true);
    expect(selects()[0]?.value).toBe("elf|phb");
  });
});
