import { render } from "@solidjs/web";
import { afterEach, describe, expect, it } from "vitest";
import { GroupItems, ItemFacts, itemFacts, price } from "./compendiumItem";
import { EntryBlock, type EntryLink } from "./compendiumText";

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  document.body.innerHTML = "";
});

function show(view: () => unknown) {
  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(view as () => never, host);
  return host;
}

// Fields as 5etools stores a mundane weapon: no text at all.
const longsword = {
  name: "Longsword",
  type: "M",
  rarity: "none",
  weight: 3,
  value: 1500,
  weaponCategory: "martial",
  property: ["V"],
  dmg1: "1d8",
  dmgType: "S",
  dmg2: "1d10",
  weapon: true,
};

describe("item facts", () => {
  it("shows a weapon's kind, cost, weight, damage and properties", () => {
    const facts = Object.fromEntries(itemFacts(longsword));
    expect(facts).toMatchObject({
      Tipo: "Martial melee weapon",
      Preço: "15 gp",
      Peso: "3 lb.",
      Dano: "{@damage 1d8} slashing",
      Propriedades: "{@itemProperty V|PHB|Versatile} ({@damage 1d10})",
    });
  });

  it("shows armor class and requirements, and 2024 properties and mastery", () => {
    expect(
      Object.fromEntries(
        itemFacts({ type: "HA", ac: 18, strength: "15", stealth: true, value: 150000 }),
      ),
    ).toMatchObject({
      Tipo: "Heavy armor",
      Preço: "1,500 gp",
      "Classe de Armadura": "18",
      "Força mínima": "Str 15",
      Furtividade: "Disadvantage",
    });
    expect(Object.fromEntries(itemFacts({ type: "LA", ac: 11 }))).toMatchObject({
      "Classe de Armadura": "11 + Dex modifier",
    });
    const facts = Object.fromEntries(
      itemFacts({ type: "M|XPHB", property: ["F|XPHB"], mastery: ["Nick|XPHB"] }),
    );
    expect(facts.Propriedades).toBe("{@itemProperty F|XPHB|Finesse}");
    expect(facts.Maestria).toBe("{@itemMastery Nick|XPHB}");
  });

  it("states prices in the largest coin that fits", () => {
    expect(price(1500)).toBe("15 gp");
    expect(price(10)).toBe("1 sp");
    expect(price(5)).toBe("5 cp");
  });

  it("renders a weapon's page with links to its properties", () => {
    const links: EntryLink[] = [];
    const host = show(() => <ItemFacts data={longsword} onLink={(l) => links.push(l)} />);
    expect(host.textContent).toContain("Martial melee weapon");
    expect(host.textContent).toContain("15 gp");
    const versatile = [...host.querySelectorAll("button")].find(
      (b) => b.textContent === "Versatile",
    );
    versatile?.click();
    expect(links).toEqual([{ kind: "item_property", key: "v|phb" }]);
  });
});

describe("item groups", () => {
  const holySymbol = { name: "Holy Symbol", source: "PHB", items: ["Amulet|phb", "Emblem|phb"] };

  it("lists the group's items as links", () => {
    const links: EntryLink[] = [];
    const host = show(() => <GroupItems data={holySymbol} onLink={(l) => links.push(l)} />);
    const buttons = [...host.querySelectorAll("button")];
    expect(buttons.map((b) => b.textContent)).toEqual(["Amulet", "Emblem"]);
    buttons[1]?.click();
    expect(links).toEqual([{ kind: "item", key: "emblem|phb" }]);
  });

  it("lists nothing when the text already names them, or for a single item", () => {
    const hidden = { ...holySymbol, itemsHidden: true };
    expect(show(() => <GroupItems data={hidden} onLink={() => {}} />).textContent).toBe("");
    dispose?.();
    expect(show(() => <GroupItems data={longsword} onLink={() => {}} />).textContent).toBe("");
  });
});

describe("tables", () => {
  it("shows cells that span several columns", () => {
    const host = show(() => (
      <EntryBlock
        entry={{
          type: "table",
          colLabels: ["Name", "Cost"],
          rows: [
            [{ type: "cell", width: 2, entry: "{@i Simple Melee Weapons}" }],
            { type: "row", row: ["{@item Club|PHB}", "1 sp"] },
          ],
        }}
        onLink={() => {}}
      />
    ));
    const heading = host.querySelector("td");
    expect(heading?.getAttribute("colspan")).toBe("2");
    expect(heading?.textContent).toBe("Simple Melee Weapons");
    expect(host.textContent).toContain("Club");
  });
});
