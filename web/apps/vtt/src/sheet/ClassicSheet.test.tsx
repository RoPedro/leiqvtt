import type { Sheet, SheetAbility, SheetSkill } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ClassicSheet } from "./ClassicSheet";
import type { FeatureStore } from "./featureStore";
import type { SheetStore } from "./sheetStore";

vi.mock("../api", () => ({
  api: {
    compendiumSearch: vi.fn(async () => ({ entries: [], more: false })),
    compendiumRaces: vi.fn(async () => ({ races: [] })),
  },
}));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const ABILITIES: SheetAbility[] = ["str", "dex", "con", "int", "wis", "cha"];
const SKILLS: [SheetSkill, SheetAbility][] = [
  ["acrobatics", "dex"],
  ["athletics", "str"],
  ["stealth", "dex"],
];

/** A level 5 sheet: Str 16 with a proficient save, Athletics proficient, Stealth expertise. */
function sheet(canEdit: boolean): Sheet {
  return {
    document_id: "doc-1",
    version: 1,
    actor_id: "actor-1",
    kind: "pc",
    name: "Thorin",
    can_edit: canEdit,
    level: 5,
    alignment: "none",
    proficiency_bonus: 3,
    abilities: ABILITIES.map((ability) => ({
      ability,
      score: ability === "str" ? 16 : 10,
      modifier: ability === "str" ? 3 : 0,
      save_bonus: ability === "str" ? 6 : 0,
      save_proficiency: ability === "str" ? "proficient" : "none",
    })),
    skills: SKILLS.map(([skill, ability]) => ({
      skill,
      ability,
      bonus: skill === "athletics" ? 6 : skill === "stealth" ? 6 : 0,
      proficiency:
        skill === "athletics" ? "proficient" : skill === "stealth" ? "expertise" : "none",
    })),
    passive_perception: 10,
    passive_insight: 12,
    initiative: 0,
    hit_points: { current: 40, max: 45, temporary: 0 },
    death_saves: { successes: 0, failures: 0 },
    spell_save_dc: 11,
    spell_attack_bonus: 3,
    actions: [],
    auto_damage: false,
  };
}

function fakeStore(initial: Sheet) {
  const [current] = createSignal<Sheet | undefined>(initial);
  const store: SheetStore = {
    gameId: "game-1",
    documentId: "doc-1",
    sheet: current,
    failed: () => false,
    error: () => undefined,
    update: vi.fn(async () => true),
    roll: vi.fn(async () => {}),
    rollAction: vi.fn(async () => {}),
  };
  return store;
}

function fakeFeatures(): FeatureStore {
  return {
    gameId: "game-1",
    documentId: "doc-1",
    list: () => ({
      document_id: "doc-1",
      level: 5,
      hit_die: 12,
      race_choices: [],
      background_choices: [],
      proficiencies: [],
      features: [],
    }),
    error: () => undefined,
    setClass: vi.fn(async () => {}),
    setRace: vi.fn(async () => {}),
    setBackground: vi.fn(async () => {}),
    update: vi.fn(async () => {}),
    share: vi.fn(async () => {}),
    open: vi.fn(),
  };
}

describe("ClassicSheet", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (canEdit: boolean) => {
    const store = fakeStore(sheet(canEdit));
    dispose = render(() => <ClassicSheet store={store} features={fakeFeatures()} />, host);
    await flush();
    return store;
  };

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });

  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const scoreInputs = () => [...host.querySelectorAll<HTMLInputElement>(".ability-box__score")];
  const bubbles = () => [
    ...host.querySelectorAll<HTMLInputElement>(
      ".classic-sheet__skills .sheet-bubble:not(.sheet-bubble--small)",
    ),
  ];
  const expertise = () => [...host.querySelectorAll<HTMLInputElement>(".sheet-bubble--small")];

  it("shows the server's numbers in the sheet's places", async () => {
    await mount(true);
    expect(host.querySelector(".classic-sheet__name")?.textContent).toBe("Thorin");
    expect(scoreInputs().map((input) => input.value)).toEqual(["16", "10", "10", "10", "10", "10"]);
    expect(host.querySelector(".ability-box__modifier")?.textContent).toBe("+3");
    expect(host.querySelector(".sheet-stat__value")?.textContent).toBe("+3");
    // Strength: save, Athletics; Dexterity: save, Acrobatics, Stealth; then four saves.
    expect(bubbles().map((b) => b.checked)).toEqual([
      true,
      true,
      false,
      false,
      true,
      false,
      false,
      false,
      false,
    ]);
    // Athletics, Acrobatics, Stealth.
    expect(expertise().map((b) => b.checked)).toEqual([false, false, true]);
  });

  it("puts each skill under its ability, after the saving throw", async () => {
    await mount(true);
    const groups = [...host.querySelectorAll(".ability-group")].map((group) =>
      [...group.querySelectorAll(".sheet-row .sheet-roll")].map((name) => name.textContent),
    );
    expect(groups).toEqual([
      ["Resistência", "Atletismo"],
      ["Resistência", "Acrobacia", "Furtividade"],
      ["Resistência"],
      ["Resistência"],
      ["Resistência"],
      ["Resistência"],
    ]);
  });

  it("keeps the columns in order: skills, actions under combat, features", async () => {
    await mount(true);
    const columns = [...(host.querySelector(".classic-sheet__grid")?.children ?? [])];
    expect(columns.map((column) => column.className)).toEqual([
      "classic-sheet__skills",
      "classic-sheet__actions",
      "classic-sheet__features",
    ]);
    const middle = [...(columns[1]?.children ?? [])];
    expect(middle[0]?.classList.contains("combat-box")).toBe(true);
    expect(middle[1]?.classList.contains("actions-box")).toBe(true);
    expect(columns[2]?.querySelector(".features-box")).not.toBeNull();
    // Armor class and speed only keep their place.
    const filled = [...host.querySelectorAll(".combat-stat__value")].map((v) => v.textContent);
    expect(filled).toEqual(["0", "5d12"]);
    expect(host.querySelectorAll(".combat-stat--empty")).toHaveLength(2);
  });

  it("shows no hit points when the server keeps them (an NPC, for players)", async () => {
    const { hit_points: _, death_saves: __, ...hidden } = sheet(false);
    const store = fakeStore(hidden);
    dispose = render(() => <ClassicSheet store={store} features={fakeFeatures()} />, host);
    await flush();
    expect(host.querySelector(".hit-points")).toBeNull();
    const titles = [...host.querySelectorAll<HTMLElement>(".combat-stat--empty")].map(
      (box) => box.title,
    );
    expect(titles.filter((t) => t.startsWith("Só o mestre"))).toHaveLength(3);
  });

  it("stacks actions first in a narrow window, and remembers another choice", async () => {
    await mount(true);
    const grid = () => host.querySelector(".classic-sheet__grid");
    const buttons = [...host.querySelectorAll<HTMLButtonElement>(".classic-sheet__stacks button")];
    expect(buttons.map((b) => b.textContent)).toEqual([
      "Ações primeiro",
      "Perícias primeiro",
      "Rolagem livre",
    ]);
    expect(grid()?.classList.contains("classic-sheet__grid--actions")).toBe(true);
    buttons[2]?.click();
    await flush();
    expect(grid()?.classList.contains("classic-sheet__grid--free")).toBe(true);
    expect(localStorage.getItem("leiqvtt.layout.sheet.stack")).toBe("free");
    buttons[0]?.click();
    await flush();
  });

  it("puts each ability's name on its box's top border", async () => {
    for (const canEdit of [true, false]) {
      await mount(canEdit);
      const legends = [...host.querySelectorAll("fieldset.ability-box > legend")];
      expect(legends).toHaveLength(6);
      expect(legends.every((legend) => legend.querySelector(".ability-box__name"))).toBe(true);
      // The icons are kept for later but not shown on the sheet.
      expect(host.querySelector(".ability-icon")).toBeNull();
      dispose?.();
      host.replaceChildren();
    }
  });

  it("rolls the clicked ability, save or skill", async () => {
    const store = await mount(true);
    const rolls = [
      ...host.querySelectorAll<HTMLButtonElement>(".classic-sheet__skills .sheet-roll"),
    ];
    // 6 ability boxes, 6 saves, 3 skills; Strength's come first.
    expect(rolls).toHaveLength(15);
    rolls[0]?.click();
    rolls[1]?.click();
    rolls[2]?.click();
    expect(store.roll).toHaveBeenNthCalledWith(1, { type: "ability", data: "str" });
    expect(store.roll).toHaveBeenNthCalledWith(2, { type: "save", data: "str" });
    expect(store.roll).toHaveBeenNthCalledWith(3, { type: "skill", data: "athletics" });
  });

  it("sends only the change when a score or proficiency is edited", async () => {
    const store = await mount(true);
    const dex = scoreInputs()[1];
    if (!dex) throw new Error("no Dexterity score");
    dex.value = "14";
    dex.dispatchEvent(new Event("change", { bubbles: true }));
    expect(store.update).toHaveBeenLastCalledWith({ abilities: [{ ability: "dex", score: 14 }] });

    const acrobatics = bubbles()[3];
    acrobatics?.click();
    expect(store.update).toHaveBeenLastCalledWith({
      skill_proficiencies: [{ skill: "acrobatics", proficiency: "proficient" }],
    });
    expertise()[0]?.click(); // Athletics: proficient → expertise
    expect(store.update).toHaveBeenLastCalledWith({
      skill_proficiencies: [{ skill: "athletics", proficiency: "expertise" }],
    });
    expertise()[2]?.click(); // Stealth: expertise → proficient
    expect(store.update).toHaveBeenLastCalledWith({
      skill_proficiencies: [{ skill: "stealth", proficiency: "proficient" }],
    });
    bubbles()[0]?.click(); // Strength save: on → off
    expect(store.update).toHaveBeenLastCalledWith({
      save_proficiencies: [{ ability: "str", proficiency: "none" }],
    });

    const level = host.querySelector<HTMLInputElement>(".sheet-number--level");
    if (!level) throw new Error("no level");
    level.value = "6";
    level.dispatchEvent(new Event("change", { bubbles: true }));
    expect(store.update).toHaveBeenLastCalledWith({ level: 6 });
  });

  it("puts a score outside 0–30 back instead of sending it", async () => {
    const store = await mount(true);
    for (const value of ["31", "-1", "12.5", ""]) {
      const str = scoreInputs()[0];
      if (!str) throw new Error("no Strength score");
      str.value = value;
      str.dispatchEvent(new Event("change", { bubbles: true }));
      expect(str.value, value).toBe("16");
    }
    expect(store.update).not.toHaveBeenCalled();
  });

  it("is read-only for someone who can't edit it", async () => {
    const store = await mount(false);
    expect(host.querySelectorAll(".sheet-roll:enabled")).toHaveLength(0);
    expect(scoreInputs().every((input) => input.disabled)).toBe(true);
    expect(bubbles().every((bubble) => bubble.disabled)).toBe(true);
    expect(host.querySelector<HTMLInputElement>(".sheet-number--level")?.disabled).toBe(true);
    expect(store.roll).not.toHaveBeenCalled();
  });
});
