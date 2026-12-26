import type { CompendiumEntrySummary, SheetFeature, SheetFeatures } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { ClassPicker, withCurrent } from "./ClassPicker";
import { FeaturesBox } from "./FeaturesBox";
import { type FeatureStore, showFeatureTab } from "./featureStore";

vi.mock("../api", () => ({
  api: { compendiumSearch: vi.fn(), compendiumEntry: vi.fn() },
}));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const feature = (name: string, more: Partial<SheetFeature> = {}): SheetFeature => ({
  kind: "class_feature",
  key: `${name.toLowerCase()}|tester|phb|1|phb`,
  name,
  origin: "Tester",
  level: 1,
  status: "shown",
  added: false,
  ...more,
});

const TESTER = { key: "tester|phb", name: "Tester", source: "PHB" };
const LIST: SheetFeatures = {
  document_id: "doc-1",
  level: 3,
  class: TESTER,
  subclass_level: 3,
  race_choices: [],
  background_choices: [],
  proficiencies: [],
  features: [
    feature("Fury", { action: "bonus" }),
    feature("Tough", { level: 2 }),
    feature("Second Look", { status: "optional" }),
    feature("Old Trick", { status: "hidden" }),
  ],
};

function fakeStore(list: SheetFeatures) {
  const store: FeatureStore = {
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
  return store;
}

describe("features column", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    vi.mocked(api.compendiumSearch).mockResolvedValue({ entries: [], more: false });
  });
  afterEach(() => {
    dispose?.();
    host.remove();
    showFeatureTab("doc-1", "class");
  });

  const mount = async (list: SheetFeatures, canEdit = true) => {
    const store = fakeStore(list);
    dispose = render(() => <FeaturesBox features={store} canEdit={canEdit} />, host);
    await flush();
    return store;
  };
  /** The box without its closed tab, which stays mounted. */
  const open = <E extends Element>(selector: string) =>
    [...host.querySelectorAll<E>(selector)].filter((each) => !each.closest("[inert]"));
  const button = (text: string) =>
    open<HTMLButtonElement>("button").find((b) => b.textContent?.trim() === text);
  const paneText = () =>
    open('[role="tabpanel"]')
      .map((pane) => pane.textContent)
      .join();

  it("shows title, action type, origin and level", async () => {
    await mount(LIST);
    const rows = [...host.querySelectorAll(".feature")];
    expect(rows).toHaveLength(2);
    expect(rows[0]?.querySelector(".feature__name")?.textContent).toBe("Fury");
    expect(rows[0]?.querySelector(".feature__action")?.textContent).toBe("Ação bônus");
    expect(rows[0]?.querySelector(".feature__origin")?.textContent).toBe("Tester, nível 1");
    // No label when it needs no action.
    expect(rows[1]?.querySelector(".feature__action")).toBeNull();
    // Level 3 without a subclass: say so.
    expect(host.textContent).toContain("Escolha uma subclasse");
  });

  it("opens the description on click, and shares only from the icon", async () => {
    const store = await mount(LIST);
    host.querySelector<HTMLButtonElement>(".feature__open")?.click();
    expect(store.open).toHaveBeenCalledWith(LIST.features[0], "Fury");
    expect(store.share).not.toHaveBeenCalled();
    host.querySelector<HTMLButtonElement>(".feature__share")?.click();
    expect(store.share).toHaveBeenCalledWith(LIST.features[0]);
    expect(store.open).toHaveBeenCalledTimes(1);
  });

  it("hides, takes and relabels features in edit mode", async () => {
    const store = await mount(LIST);
    expect(host.textContent).not.toContain("Second Look");
    button("Editar")?.click();
    await flush();
    button("Ocultar")?.click();
    expect(store.update).toHaveBeenLastCalledWith({
      kind: "class_feature",
      key: "fury|tester|phb|1|phb",
      shown: false,
    });
    button("Adicionar")?.click();
    expect(store.update).toHaveBeenLastCalledWith(
      expect.objectContaining({ key: "second look|tester|phb|1|phb", shown: true }),
    );
    button("Mostrar")?.click();
    expect(store.update).toHaveBeenLastCalledWith(
      expect.objectContaining({ key: "old trick|tester|phb|1|phb", shown: true }),
    );
    const select = host.querySelector<HTMLSelectElement>(".feature select");
    if (!select) throw new Error("no action type");
    expect(select.value).toBe("bonus");
    select.value = "reaction";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    expect(store.update).toHaveBeenLastCalledWith({
      kind: "class_feature",
      key: "fury|tester|phb|1|phb",
      action: "reaction",
    });
  });

  const names = () => open(".feature .feature__name").map((name) => name.textContent);
  const tab = (text: string) => {
    const found = [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (each) => each.textContent?.trim() === text,
    );
    if (!found) throw new Error(`no ${text} tab`);
    return found;
  };

  it("splits the class's and the origin's features and descriptions into tabs", async () => {
    const aboutRace = { kind: "race", key: "elf (high)|phb" };
    const aboutSubclass = { kind: "subclass_feature", key: "path of tests" };
    const aboutBackground = { kind: "background", key: "sage|phb" };
    const store = await mount({
      ...LIST,
      background: { key: "sage|phb", name: "Sage", source: "PHB", about: aboutBackground },
      subclass: { key: "tests", name: "Path of Tests", source: "PHB", about: aboutSubclass },
      race: { key: "elf|phb", name: "Elf", source: "PHB" },
      subrace: { key: "elf (high)|phb", name: "High", source: "PHB", about: aboutRace },
      features: [
        ...LIST.features,
        feature("Darkvision", {
          kind: "race_trait",
          key: "elf (high)|phb|darkvision",
          given_by: "race",
        }),
        feature("Researcher", { kind: "background_feature", given_by: "background" }),
        feature("Lucky", { kind: "feat", given_by: "background" }),
        feature("Tavern Brawler", { kind: "feat", added: true }),
      ],
    });
    expect(tab("Classe").getAttribute("aria-selected")).toBe("true");
    expect(names()).toEqual(["Fury", "Tough", "Tavern Brawler"]);
    expect(button("Sobre Elf (High)")).toBeUndefined();
    expect(button("Sobre Sage")).toBeUndefined();
    button("Sobre Path of Tests")?.click();
    expect(store.open).toHaveBeenLastCalledWith(aboutSubclass, "Path of Tests");

    tab("Origem").click();
    await flush();
    expect(tab("Origem").getAttribute("aria-selected")).toBe("true");
    expect(names()).toEqual(["Darkvision", "Researcher", "Lucky"]);
    // The race's description first, the background's beneath it.
    expect(open(".features-box__about").map((each) => each.textContent)).toEqual([
      "Sobre Elf (High)",
      "Sobre Sage",
    ]);
    button("Sobre Sage")?.click();
    expect(store.open).toHaveBeenLastCalledWith(aboutBackground, "Sage");
    expect(button("Sobre Path of Tests")).toBeUndefined();
    button("Sobre Elf (High)")?.click();
    expect(store.open).toHaveBeenLastCalledWith(aboutRace, "Elf (High)");

    // Editing hides traits, but only the class tab adds from the compendium.
    button("Editar")?.click();
    await flush();
    expect(paneText()).not.toContain("Second Look");
    expect(paneText()).not.toContain("Adicionar do compêndio");
    button("Ocultar")?.click();
    expect(store.update).toHaveBeenLastCalledWith({
      kind: "race_trait",
      key: "elf (high)|phb|darkvision",
      shown: false,
    });
  });

  it("asks for a race or background only in the origin tab", async () => {
    await mount(LIST);
    expect(paneText()).not.toContain("Escolha uma raça");
    tab("Origem").click();
    await flush();
    expect(paneText()).toContain("Escolha uma raça");
    expect(paneText()).not.toContain("Escolha uma subclasse");
  });

  it("only lets viewers read", async () => {
    await mount(LIST, false);
    expect(host.querySelectorAll(".feature__open")).toHaveLength(2);
    expect(host.querySelector(".feature__share")).toBeNull();
    expect(button("Editar")).toBeUndefined();
  });

  it("keeps the subclass in its place, greyed out, while there's none to pick", async () => {
    vi.mocked(api.compendiumEntry).mockResolvedValue({
      kind: "class",
      ...TESTER,
      source_name: "PHB",
      page: null,
      data: {},
      subclasses: [],
    });
    const subclass = () => host.querySelectorAll("select")[1];
    const show = async (list: SheetFeatures) => {
      dispose?.();
      dispose = render(
        () => <ClassPicker features={fakeStore(list)} canEdit level={list.level} />,
        host,
      );
      await flush();
      await flush();
    };
    const { class: _, ...noClass } = LIST;
    await show(noClass);
    expect(subclass()?.disabled).toBe(true);
    expect(subclass()?.textContent).toBe("Nenhuma opção de subclasse");

    await show({ ...LIST, level: 1 });
    expect(subclass()?.disabled).toBe(true);
    expect(subclass()?.textContent).toBe("Nenhuma opção de subclasse");
    expect(subclass()?.closest("label")?.title ?? subclass()?.title).toContain("3");
  });

  it("picks a class, then one of its subclasses", async () => {
    const entry = (key: string, name: string): CompendiumEntrySummary => ({
      kind: "class",
      key,
      name,
      source: "PHB",
    });
    vi.mocked(api.compendiumSearch).mockResolvedValue({
      entries: [entry("mender|phb", "Mender"), entry("tester|phb", "Tester")],
      more: false,
    });
    vi.mocked(api.compendiumEntry).mockResolvedValue({
      ...entry("tester|phb", "Tester"),
      source_name: "PHB",
      page: null,
      data: {},
      subclasses: [entry("tests|tester|phb|phb", "Path of Tests")],
    });
    const store = fakeStore(LIST);
    dispose = render(() => <ClassPicker features={store} canEdit level={3} />, host);
    await flush();
    await flush();
    const [klass, subclass] = [...host.querySelectorAll("select")];
    if (!klass || !subclass) throw new Error("two choices");
    expect(klass.value).toBe("tester|phb");
    subclass.value = "tests|tester|phb|phb";
    subclass.dispatchEvent(new Event("change", { bubbles: true }));
    expect(store.setClass).toHaveBeenLastCalledWith("tester|phb", "tests|tester|phb|phb");
    klass.value = "mender|phb";
    klass.dispatchEvent(new Event("change", { bubbles: true }));
    expect(store.setClass).toHaveBeenLastCalledWith("mender|phb");
    // A class the compendium stopped listing stays selectable while it's on the sheet.
    expect(withCurrent([entry("mender|phb", "Mender")], TESTER)[0]).toBe(TESTER);
  });
});
