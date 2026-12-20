import type { CompendiumEntry } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, describe, expect, it } from "vitest";
import { ClassView, featureRefs, SubclassView, tableCell, tableGroups } from "./compendiumClass";
import { type EntryLink, IncludedContext } from "./compendiumText";

const entry = (kind: string, key: string, name: string, data: Record<string, unknown>) =>
  ({ kind, key, name, source: "PHB", source_name: "PHB", page: null, data }) as CompendiumEntry;

const finder = (included: CompendiumEntry[]) => (link: EntryLink) =>
  included.find((e) => e.kind === link.kind && e.key === link.key);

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

describe("class tables", () => {
  it("formats the cells 5etools uses", () => {
    expect(tableCell(3)).toBe("3");
    expect(tableCell(0)).toBe("—");
    expect(tableCell({ type: "bonus", value: 2 })).toBe("+2");
    expect(tableCell({ type: "bonusSpeed", value: 10 })).toBe("+10 ft.");
    expect(tableCell({ type: "dice", toRoll: [{ number: 1, faces: 6 }] })).toBe("1d6");
  });

  it("reads spell slot groups as well as plain ones", () => {
    const groups = tableGroups(
      {
        classTableGroups: [
          { colLabels: ["Rages"], rows: [["2"]] },
          { title: "Spell Slots", colLabels: ["1st"], rowsSpellProgression: [[2]] },
        ],
      },
      "classTableGroups",
    );
    expect(groups).toEqual([
      { title: undefined, labels: ["Rages"], rows: [["2"]] },
      { title: "Spell Slots", labels: ["1st"], rows: [["2"]] },
    ]);
  });

  it("lists a class's features with their level and stored key", () => {
    expect(
      featureRefs(
        {
          classFeatures: [
            "Second Wind|Fighter||1",
            { classFeature: "Martial Archetype|Fighter||3", gainSubclassFeature: true },
          ],
        },
        "classFeatures",
      ),
    ).toEqual([
      {
        level: 1,
        name: "Second Wind",
        link: { kind: "class_feature", key: "second wind|fighter|phb|1|phb" },
      },
      {
        level: 3,
        name: "Martial Archetype",
        link: { kind: "class_feature", key: "martial archetype|fighter|phb|3|phb" },
      },
    ]);
  });
});

describe("ClassView", () => {
  it("shows the basics, the progression table, every feature's text and the subclasses", () => {
    const secondWind = entry("class_feature", "second wind|fighter|phb|1|phb", "Second Wind", {
      entries: ["You can regain hit points."],
    });
    const fighter = {
      ...entry("class", "fighter|phb", "Fighter", {
        hd: { number: 1, faces: 10 },
        proficiency: ["str", "con"],
        classFeatures: ["Second Wind|Fighter||1"],
        subclassTitle: "Martial Archetype",
      }),
      included: [secondWind],
      subclasses: [
        { kind: "subclass", key: "champion|fighter|phb|phb", name: "Champion", source: "PHB" },
      ],
    };
    const host = show(() => (
      <ClassView entry={fighter} find={finder(fighter.included)} onLink={() => {}} />
    ));
    const text = host.textContent ?? "";
    expect(text).toContain("1d10");
    expect(text).toContain("Strength, Constitution");
    expect(host.querySelectorAll("tbody tr")).toHaveLength(20);
    expect(host.querySelector("tbody tr")?.textContent).toContain("+2");
    expect(text).toContain("You can regain hit points.");
    expect(text).toContain("Martial Archetype");
    expect(text).toContain("Champion");
  });
});

describe("SubclassView", () => {
  it("shows every level's feature, and the features the first one points at in place", () => {
    const intro = entry("subclass_feature", "cavalier|fighter|phb|cavalier|xge|3|xge", "Cavalier", {
      entries: [
        "Mounted combat.",
        {
          type: "refSubclassFeature",
          subclassFeature: "Born to the Saddle|Fighter||Cavalier|XGE|3",
        },
      ],
    });
    const saddle = entry(
      "subclass_feature",
      "born to the saddle|fighter|phb|cavalier|xge|3|xge",
      "Born to the Saddle",
      { entries: ["Advantage to stay mounted."] },
    );
    const line = entry(
      "subclass_feature",
      "hold the line|fighter|phb|cavalier|xge|10|xge",
      "Hold the Line",
      { entries: ["Speed becomes 0."] },
    );
    const cavalier = {
      ...entry("subclass", "cavalier|fighter|phb|xge", "Cavalier", {
        subclassFeatures: [
          "Cavalier|Fighter||Cavalier|XGE|3",
          "Hold the Line|Fighter||Cavalier|XGE|10",
        ],
      }),
      included: [intro, line, saddle],
    };
    const find = finder(cavalier.included);
    const host = show(() => (
      <IncludedContext value={find}>
        <SubclassView entry={cavalier} find={find} onLink={() => {}} />
      </IncludedContext>
    ));
    const text = host.textContent ?? "";
    expect(text).toContain("Advantage to stay mounted.");
    expect(text).toContain("Hold the Line");
    expect(text).toContain("Speed becomes 0.");
    expect(text).toContain("Nível 10");
  });
});
