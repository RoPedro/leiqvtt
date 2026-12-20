import { ApiRequestError } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { setAllEditionsChoice } from "../compendium";
import type { Role } from "../session";
import { CompendiumTab, gainedAt } from "./CompendiumTab";

vi.mock("../api", () => ({
  api: { compendiumSearch: vi.fn(), compendiumEntry: vi.fn(), compendiumSources: vi.fn() },
}));
const game = vi.hoisted(() => ({ players_can_see_monsters: false, rules_edition: "2014" }));
vi.mock("../games", () => ({ findGame: () => game }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("CompendiumTab", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (role: Role) => {
    host = document.createElement("div");
    document.body.append(host);
    dispose = render(() => <CompendiumTab gameId="game-1" role={role} />, host);
    await flush();
    await flush();
  };

  beforeEach(() => {
    localStorage.clear();
    setAllEditionsChoice(false);
    game.players_can_see_monsters = false;
    vi.mocked(api.compendiumSearch).mockReset();
    vi.mocked(api.compendiumEntry).mockReset();
    vi.mocked(api.compendiumSearch).mockResolvedValue({
      entries: [{ kind: "spell", key: "fireball|phb", name: "Fireball", source: "PHB" }],
      more: false,
    });
  });

  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const kindOptions = () =>
    [...host.querySelectorAll("select option")].map((option) => option.textContent);

  it("lists the game's compendium and offers monsters only to the GM", async () => {
    await mount("player");
    expect(api.compendiumSearch).toHaveBeenCalledWith("game-1", {
      q: "",
      kinds: [],
      allEditions: false,
      offset: 0,
      limit: 50,
    });
    expect(host.textContent).toContain("Fireball");
    expect(kindOptions()).not.toContain("Monstros");
    dispose?.();
    host.remove();

    await mount("gm");
    expect(kindOptions()).toContain("Monstros");
  });

  it("offers monsters to players when the GM allows it", async () => {
    game.players_can_see_monsters = true;
    await mount("player");
    expect(kindOptions()).toContain("Monstros");
  });

  it("sends the person's own all-editions choice", async () => {
    setAllEditionsChoice(true);
    await mount("player");
    expect(vi.mocked(api.compendiumSearch).mock.calls.at(-1)?.[1]).toMatchObject({
      allEditions: true,
    });
  });

  it("opens an entry, follows a link inside it, and goes back", async () => {
    vi.mocked(api.compendiumEntry).mockImplementation(async (_game, kind, key) =>
      key === "fireball|phb"
        ? {
            kind,
            key,
            name: "Fireball",
            source: "PHB",
            source_name: "Player's Handbook (2014)",
            page: 241,
            data: { entries: ["Each creature makes a {@condition prone} save."] },
          }
        : {
            kind,
            key,
            name: "Prone",
            source: "PHB",
            source_name: "Player's Handbook (2014)",
            page: 292,
            data: { entries: ["You crawl."] },
          },
    );
    await mount("player");
    host.querySelector<HTMLButtonElement>(".compendium__result")?.click();
    await flush();
    expect(host.querySelector("h3")?.textContent).toBe("Fireball");
    expect(host.textContent).toContain("pág. 241");

    host.querySelector<HTMLButtonElement>(".entry-text__link")?.click();
    await flush();
    expect(api.compendiumEntry).toHaveBeenLastCalledWith("game-1", "condition", "prone|phb", false);
    expect(host.querySelector("h3")?.textContent).toBe("Prone");

    host.querySelector<HTMLButtonElement>(".compendium__entry > .link-button")?.click();
    await flush();
    expect(host.querySelector("h3")?.textContent).toBe("Fireball");
  });

  it("says when an entry isn't available in this game", async () => {
    vi.mocked(api.compendiumEntry).mockRejectedValue(
      new ApiRequestError(404, "compendium_entry_not_found", "hidden"),
    );
    await mount("player");
    host.querySelector<HTMLButtonElement>(".compendium__result")?.click();
    await flush();
    expect(host.querySelector('[role="alert"]')?.textContent).toBe(
      "Esse item não está disponível neste jogo.",
    );
  });
});

describe("gainedAt", () => {
  it("names each class once, linked, without levels; the book only when needed", () => {
    expect(
      gainedAt([
        { class_name: "Fighter", class_source: "PHB", level: 8 },
        { class_name: "Bard", class_source: "PHB", level: 8 },
        { class_name: "Ranger", class_source: "PHB", level: 8 },
        { class_name: "Ranger", class_source: "XPHB", level: 8 },
        { class_name: "Cleric", class_source: "PHB", subclass: "Forge", level: 8 },
      ]),
    ).toEqual([
      { label: "Fighter", link: { kind: "class", key: "fighter|phb" } },
      { label: "Bard", link: { kind: "class", key: "bard|phb" } },
      { label: "Ranger (PHB)", link: { kind: "class", key: "ranger|phb" } },
      { label: "Ranger (XPHB)", link: { kind: "class", key: "ranger|xphb" } },
      { label: "Cleric: Forge", link: { kind: "class", key: "cleric|phb" } },
    ]);
  });
});
