import { describe, expect, it } from "vitest";
import { abilityFormula, parseInline, refLink, spellcastingLines } from "./compendiumText";

describe("parseInline", () => {
  it("turns 5etools tags into text, terms and links", () => {
    expect(
      parseInline("Cast {@spell fireball} for {@damage 8d6} fire damage ({@dc 15}), {@b once}."),
    ).toEqual([
      { type: "text", text: "Cast " },
      { type: "link", text: "fireball", link: { kind: "spell", key: "fireball|phb" } },
      { type: "text", text: " for " },
      { type: "term", text: "8d6" },
      { type: "text", text: " fire damage (" },
      { type: "term", text: "DC 15" },
      { type: "text", text: "), " },
      { type: "bold", children: [{ type: "text", text: "once" }] },
      { type: "text", text: "." },
    ]);
  });

  it("uses a tag's source and display text, and maps creatures to monsters", () => {
    expect(parseInline("{@creature goblin|XMM|Goblins}")).toEqual([
      { type: "link", text: "Goblins", link: { kind: "monster", key: "goblin|xmm" } },
    ]);
    expect(parseInline("{@hit 7} and {@filter cleric spells|spells|class=cleric}")).toEqual([
      { type: "term", text: "+7" },
      { type: "text", text: " and " },
      { type: "text", text: "cleric spells" },
    ]);
  });
});

describe("abilityFormula", () => {
  it("words the spellcasting DC and attack blocks instead of showing just their name", () => {
    expect(abilityFormula({ type: "abilityDc", name: "Spell", attributes: ["cha"] })).toEqual([
      "Spell save DC",
      "8 + your proficiency bonus + your Charisma modifier",
    ]);
    expect(
      abilityFormula({ type: "abilityAttackMod", name: "Spell", attributes: ["int", "wis"] }),
    ).toEqual([
      "Spell attack modifier",
      "your proficiency bonus + your Intelligence or Wisdom modifier",
    ]);
    expect(abilityFormula({ type: "entries", name: "Spell" })).toBeUndefined();
  });
});

describe("refLink", () => {
  it("links feature references to the keys the importer stores", () => {
    expect(
      refLink({ type: "refClassFeature", classFeature: "Channel Divinity: Turn Undead|Cleric||2" }),
    ).toEqual({
      text: "Channel Divinity: Turn Undead",
      link: { kind: "class_feature", key: "channel divinity: turn undead|cleric|phb|2|phb" },
    });
    expect(
      refLink({
        type: "refSubclassFeature",
        subclassFeature: "Arcana Domain Spells|Cleric|XPHB|Arcana|AU|3|AU",
      })?.link,
    ).toEqual({ kind: "subclass_feature", key: "arcana domain spells|cleric|xphb|arcana|au|3|au" });
    expect(
      refLink({ type: "refOptionalfeature", optionalfeature: "Banishing Shot|AU" })?.link,
    ).toEqual({ kind: "optional_feature", key: "banishing shot|au" });
    expect(refLink({ type: "refFeat", feat: "Druidic Warrior|XPHB" })?.link).toEqual({
      kind: "feat",
      key: "druidic warrior|xphb",
    });
  });
});

describe("spellcastingLines", () => {
  it("lists a creature's spells by frequency and slot level", () => {
    expect(
      spellcastingLines({
        will: ["{@spell mage hand}"],
        daily: { "2e": ["{@spell fly}", "{@spell shield}"], "1": ["{@spell wish}"] },
        spells: {
          "0": { spells: ["{@spell light}"] },
          "3": { slots: 2, spells: ["{@spell fireball}"] },
        },
      }),
    ).toEqual([
      ["At will:", "{@spell mage hand}"],
      ["2/day each:", "{@spell fly}, {@spell shield}"],
      ["1/day:", "{@spell wish}"],
      ["Cantrips (at will):", "{@spell light}"],
      ["Level 3 (2 slots):", "{@spell fireball}"],
    ]);
  });
});
