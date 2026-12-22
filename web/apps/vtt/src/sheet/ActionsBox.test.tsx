import type { Sheet, SheetAction } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ActionsBox, attackText, damageText } from "./ActionsBox";
import { actionEditors, closeAllActionEditors } from "./actionEditors";
import { actionTab, type SheetStore, showActionTab } from "./sheetStore";

// Texts are in pt-BR, the app's default language.
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const longsword: SheetAction = {
  id: "sword",
  definition: {
    kind: "attack",
    name: "Longsword",
    attack: { ability: "str", proficient: true, bonus: 0, crit_threshold: 20 },
    damage: [
      {
        dice: "1d8",
        ability: "str",
        bonus: 0,
        damage_type: "slashing",
        crit_dice: "",
        level_dice: [],
        upcast_dice: "",
      },
    ],
    range: "",
    description: "",
  },
  attack_bonus: 6,
  damage_formulas: ["1d8 + 3"],
};

const fireball: SheetAction = {
  id: "fireball",
  definition: {
    kind: "spell",
    name: "Fireball",
    spell_level: 3,
    damage: [
      {
        dice: "8d6",
        ability: "none",
        bonus: 0,
        damage_type: "fire",
        crit_dice: "",
        level_dice: [],
        upcast_dice: "1d6",
      },
    ],
    save: { ability: "dex", dc: { type: "spellcasting" }, half_on_success: true, effect: "" },
    range: "150 ft.",
    description: "",
  },
  save_dc: 13,
  damage_formulas: ["8d6"],
};

const fireBolt: SheetAction = {
  id: "bolt",
  definition: {
    kind: "spell",
    name: "Fire Bolt",
    spell_level: 0,
    attack: { ability: "spellcasting", proficient: true, bonus: 0, crit_threshold: 20 },
    damage: [
      {
        dice: "1d10",
        ability: "none",
        bonus: 0,
        damage_type: "fire",
        crit_dice: "",
        level_dice: [],
        upcast_dice: "",
      },
    ],
    range: "",
    description: "",
  },
  attack_bonus: 5,
  damage_formulas: ["2d10"],
};

function sheet(canEdit: boolean): Sheet {
  return {
    document_id: "doc-actions",
    actor_id: "actor-1",
    kind: "pc",
    name: "Ana",
    can_edit: canEdit,
    level: 5,
    proficiency_bonus: 3,
    abilities: [],
    skills: [],
    passive_perception: 10,
    passive_insight: 10,
    initiative: 0,
    spellcasting_ability: "int",
    spell_save_dc: 13,
    spell_attack_bonus: 5,
    actions: [longsword, fireball, fireBolt],
    auto_damage: false,
  };
}

function fakeStore(current: Sheet): SheetStore {
  const [value] = createSignal<Sheet | undefined>(current);
  return {
    gameId: "game-1",
    documentId: current.document_id,
    sheet: value,
    failed: () => false,
    error: () => undefined,
    update: vi.fn(async () => {}),
    roll: vi.fn(async () => {}),
    rollAction: vi.fn(async () => {}),
  };
}

describe("ActionsBox", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (canEdit = true) => {
    const current = sheet(canEdit);
    const store = fakeStore(current);
    dispose = render(() => <ActionsBox store={store} sheet={current} />, host);
    await flush();
    return store;
  };

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    showActionTab("doc-actions", "attack");
    closeAllActionEditors();
  });

  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const names = () =>
    [...host.querySelectorAll(".actions-box__row")].map(
      (row) => row.querySelector(".actions-box__cell")?.textContent,
    );
  const button = (text: string) =>
    [...host.querySelectorAll("button")].find((b) => b.textContent?.includes(text));

  it("lists attacks and spells under their own tabs", async () => {
    await mount();
    expect(names()).toEqual(["Longsword"]);
    expect(host.querySelector(".actions-box__number")?.textContent).toBe("+6");
    expect(host.querySelector(".actions-box__damage")?.textContent).toBe("1d8 + 3 Cortante");
    button("Magias")?.click();
    await flush();
    expect(names()).toEqual(["Fireball", "Fire Bolt"]);
    expect(host.querySelector(".actions-box__casting")?.textContent).toContain("13");
  });

  it("titles the box <sword> Ataques | Magias <staff>, with the damage switch below", async () => {
    await mount();
    const tabs = host.querySelector(".actions-box__tabs");
    expect(tabs?.textContent?.replace(/\s/g, "")).toBe("Ataques|Magias");
    const [attacks, spells] = [...host.querySelectorAll(".actions-box__tab")];
    expect(attacks?.firstElementChild?.tagName).toBe("svg");
    expect(spells?.lastElementChild?.tagName).toBe("svg");
    expect(tabs?.querySelector(".actions-box__auto")).toBeNull();
    expect(tabs?.nextElementSibling?.classList.contains("actions-box__auto")).toBe(true);
  });

  it("rolls on click; a spell that grows with its slot asks for the level first", async () => {
    const store = await mount();
    button("Longsword")?.click();
    expect(store.rollAction).toHaveBeenCalledWith("sword");

    showActionTab("doc-actions", "spell");
    await flush();
    button("Fire Bolt")?.click();
    expect(store.rollAction).toHaveBeenCalledWith("bolt");

    button("Fireball")?.click();
    await flush();
    const levels = [...host.querySelectorAll(".actions-box__slots button")].map(
      (b) => b.textContent,
    );
    expect(levels).toEqual(["3", "4", "5", "6", "7", "8", "9"]);
    (host.querySelectorAll(".actions-box__slots button")[2] as HTMLButtonElement).click();
    expect(store.rollAction).toHaveBeenCalledWith("fireball", 5);
  });

  it("opens editors instead of rolling while edit mode is on, until it's turned off", async () => {
    const store = await mount();
    button("Editar")?.click();
    await flush();
    button("Longsword")?.click();
    await flush();
    expect(store.rollAction).not.toHaveBeenCalled();
    expect(actionEditors()).toMatchObject([
      { documentId: "doc-actions", kind: "attack", actionId: "sword" },
    ]);
    button("Concluir")?.click();
    await flush();
    button("Longsword")?.click();
    expect(store.rollAction).toHaveBeenCalledWith("sword");
  });

  it("creates attacks and spells from the New menu, and switches automatic damage", async () => {
    const store = await mount();
    button("Novo")?.click();
    await flush();
    const items = [...host.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
    expect(items.map((i) => i.textContent)).toEqual(["Ataque", "Magia"]);
    items[1]?.click();
    await flush();
    expect(actionEditors().map((e) => [e.kind, e.actionId])).toEqual([["spell", undefined]]);

    const auto = host.querySelector<HTMLInputElement>(".actions-box__auto input");
    auto?.click();
    expect(store.update).toHaveBeenCalledWith({ auto_damage: true });
  });

  it("shows read-only rows to other players", async () => {
    await mount(false);
    expect(names()).toEqual(["Longsword"]);
    expect(host.querySelector(".actions-box__name")).toBeNull();
    expect(button("Editar")).toBeUndefined();
    expect(button("Novo")).toBeUndefined();
  });

  it("words attacks, saves and two damage types", () => {
    expect(attackText(fireball)).toBe("CD 13 DES");
    const meteor: SheetAction = {
      ...fireball,
      definition: {
        ...fireball.definition,
        damage: [
          {
            ...fireball.definition.damage[0],
            dice: "20d6",
          } as SheetAction["definition"]["damage"][0],
          {
            ...fireball.definition.damage[0],
            dice: "20d6",
            damage_type: "bludgeoning",
          } as SheetAction["definition"]["damage"][0],
        ],
      },
      damage_formulas: ["20d6", "20d6"],
    };
    expect(damageText(meteor)).toBe("20d6 Fogo + 20d6 Contundente");
    expect(actionTab("unknown-doc")).toBe("attack");
  });
});
