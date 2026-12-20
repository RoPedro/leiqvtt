// Class and subclass pages of the compendium: the class's basics, its progression table
// (level, proficiency bonus, features, and the class's own columns), then every feature
// in order. The features come from the entry's `included` list (sent by the server).
// Presentation only: no rules are computed here beyond the proficiency bonus column.

import type { CompendiumEntry, CompendiumEntrySummary } from "@leiqvtt/client-sdk";
import { For, Show } from "solid-js";
import {
  asArray,
  type EntryLink,
  IncludedFeature,
  InlineText,
  isRecord,
  type Json,
  refLink,
} from "./compendiumText";
import { m } from "./paraglide/messages.js";

/** A feature a class or subclass lists, at the level it's gained. */
export interface FeatureRef {
  level: number;
  name: string;
  link: EntryLink;
}

/** The features `data` lists in `field` (`classFeatures` or `subclassFeatures`). */
export function featureRefs(data: Record<string, Json>, field: string): FeatureRef[] {
  const subclass = field === "subclassFeatures";
  const out: FeatureRef[] = [];
  for (const item of asArray(data[field])) {
    const text = isRecord(item) ? (item.classFeature ?? item.subclassFeature) : item;
    if (typeof text !== "string") continue;
    const ref = refLink(
      subclass
        ? { type: "refSubclassFeature", subclassFeature: text }
        : { type: "refClassFeature", classFeature: text },
    );
    const level = Number.parseInt(text.split("|")[subclass ? 5 : 3] ?? "", 10);
    if (ref && Number.isFinite(level)) out.push({ level, name: ref.text, link: ref.link });
  }
  return out;
}

/** One cell of a class table, as text that may hold `{@…}` tags. */
export function tableCell(cell: Json): string {
  if (typeof cell === "number") return cell === 0 ? "—" : String(cell);
  if (typeof cell === "string") return cell === "0" ? "—" : cell;
  if (!isRecord(cell)) return "";
  const value = typeof cell.value === "number" ? cell.value : 0;
  switch (cell.type) {
    case "bonus":
      return `${value >= 0 ? "+" : ""}${value}`;
    case "bonusSpeed":
      return value === 0 ? "—" : `+${value} ft.`;
    case "dice":
      return asArray(cell.toRoll)
        .filter(isRecord)
        .map((d) => `${String(d.number ?? 1)}d${String(d.faces ?? "")}`)
        .join(" + ");
    default:
      return "";
  }
}

/** A table group's columns: its title (if any), labels, and the 20 rows by level. */
export interface TableGroup {
  title?: string | undefined;
  labels: string[];
  rows: string[][];
}

export function tableGroups(data: Record<string, Json>, field: string): TableGroup[] {
  return asArray(data[field])
    .filter(isRecord)
    .map((group) => ({
      title: typeof group.title === "string" ? group.title : undefined,
      labels: asArray(group.colLabels).map(String),
      rows: asArray(group.rows ?? group.rowsSpellProgression).map((row) =>
        asArray(row).map(tableCell),
      ),
    }));
}

const ABILITIES: Record<string, string> = {
  str: "Strength",
  dex: "Dexterity",
  con: "Constitution",
  int: "Intelligence",
  wis: "Wisdom",
  cha: "Charisma",
};

/** Starting proficiencies, as label → text (with `{@…}` tags). */
export function classBasics(data: Record<string, Json>): [string, string][] {
  const out: [string, string][] = [];
  const hd = data.hd;
  if (isRecord(hd) && typeof hd.faces === "number") {
    out.push([m.compendium_class_hit_die(), `${String(hd.number ?? 1)}d${hd.faces}`]);
  }
  const saves = asArray(data.proficiency).map((a) => ABILITIES[String(a)] ?? String(a));
  if (saves.length > 0) out.push([m.compendium_class_saves(), saves.join(", ")]);
  const start = isRecord(data.startingProficiencies) ? data.startingProficiencies : {};
  const words = (field: string) =>
    asArray(start[field])
      .map((item) => {
        if (typeof item === "string") return item;
        if (!isRecord(item)) return "";
        if (typeof item.full === "string") return item.full;
        if (typeof item.proficiency === "string") return item.proficiency;
        return "";
      })
      .filter((word) => word !== "")
      .join(", ");
  for (const [field, label] of [
    ["armor", m.compendium_class_armor()],
    ["weapons", m.compendium_class_weapons()],
    ["tools", m.compendium_class_tools()],
  ] as const) {
    const text = words(field);
    if (text) out.push([label, text]);
  }
  const skills = asArray(start.skills)
    .filter(isRecord)
    .map((skill) => {
      const choose = isRecord(skill.choose) ? skill.choose : undefined;
      if (choose) {
        return m.compendium_class_choose({
          count: Number(choose.count ?? 1),
          options: asArray(choose.from).map(String).join(", "),
        });
      }
      if (typeof skill.any === "number") return m.compendium_class_any_skills({ count: skill.any });
      return Object.keys(skill).join(", ");
    })
    .join("; ");
  if (skills) out.push([m.compendium_class_skills(), skills]);
  return out;
}

const proficiencyBonus = (level: number) => `+${Math.ceil(level / 4) + 1}`;

/** The progression table: one row per level, 1 to 20. */
function ProgressionTable(props: {
  groups: TableGroup[];
  features?: FeatureRef[];
  onLink: (link: EntryLink) => void;
}) {
  const levels = Array.from({ length: 20 }, (_, i) => i + 1);
  const titled = () => props.groups.some((g) => g.title);
  const featuresAt = (level: number) =>
    (props.features ?? [])
      .filter((f) => f.level === level)
      .map((f) => f.name)
      .join(", ");
  const leading = () => (props.features ? 3 : 1);
  return (
    <div class="entry-text__table-wrap">
      <table class="entry-text__table compendium__class-table">
        <thead>
          <Show when={titled()}>
            <tr>
              <th colspan={leading()} />
              <For each={props.groups}>
                {(group) => <th colspan={group.labels.length}>{group.title ?? ""}</th>}
              </For>
            </tr>
          </Show>
          <tr>
            <th>{m.compendium_class_level()}</th>
            <Show when={props.features}>
              <th>{m.compendium_class_proficiency_bonus()}</th>
              <th>{m.compendium_class_features()}</th>
            </Show>
            <For each={props.groups.flatMap((g) => g.labels)}>
              {(label) => (
                <th>
                  <InlineText text={label} onLink={props.onLink} />
                </th>
              )}
            </For>
          </tr>
        </thead>
        <tbody>
          <For each={levels}>
            {(level) => (
              <tr>
                <td>{level}</td>
                <Show when={props.features}>
                  <td>{proficiencyBonus(level)}</td>
                  <td>{featuresAt(level) || "—"}</td>
                </Show>
                <For
                  each={props.groups.flatMap((g) => g.rows[level - 1] ?? g.labels.map(() => ""))}
                >
                  {(cell) => (
                    <td>
                      <InlineText text={cell} onLink={props.onLink} />
                    </td>
                  )}
                </For>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  );
}

/** Each listed feature in order, with its level, or a link if it wasn't sent (hidden). */
function FeatureList(props: {
  features: FeatureRef[];
  find: (link: EntryLink) => CompendiumEntry | undefined;
  onLink: (link: EntryLink) => void;
}) {
  return (
    <For each={props.features}>
      {(feature) => (
        <section class="compendium__feature">
          <p class="compendium__feature-level">
            {m.compendium_class_level_n({ level: feature.level })}
          </p>
          <Show
            when={props.find(feature.link)}
            fallback={
              <button
                type="button"
                class="entry-text__link"
                onClick={() => props.onLink(feature.link)}
              >
                {feature.name}
              </button>
            }
          >
            {(entry) => <IncludedFeature entry={entry()} onLink={props.onLink} depth={1} />}
          </Show>
        </section>
      )}
    </For>
  );
}

export function ClassView(props: {
  entry: CompendiumEntry;
  find: (link: EntryLink) => CompendiumEntry | undefined;
  onLink: (link: EntryLink) => void;
}) {
  const data = () => props.entry.data as Record<string, Json>;
  const features = () => featureRefs(data(), "classFeatures");
  const subclassTitle = () =>
    typeof data().subclassTitle === "string"
      ? (data().subclassTitle as string)
      : m.compendium_class_subclasses();
  return (
    <>
      <dl class="compendium__basics">
        <For each={classBasics(data())}>
          {([label, text]) => (
            <>
              <dt>{label}</dt>
              <dd>
                <InlineText text={text} onLink={props.onLink} />
              </dd>
            </>
          )}
        </For>
      </dl>
      <ProgressionTable
        groups={tableGroups(data(), "classTableGroups")}
        features={features()}
        onLink={props.onLink}
      />
      <h4 class="compendium__section">{m.compendium_class_features()}</h4>
      <FeatureList features={features()} find={props.find} onLink={props.onLink} />
      <Show when={(props.entry.subclasses ?? []).length > 0}>
        <h4 class="compendium__section">{subclassTitle()}</h4>
        <ul class="compendium__subclasses">
          <For each={props.entry.subclasses ?? []}>
            {(subclass: CompendiumEntrySummary) => (
              <li>
                <button
                  type="button"
                  class="entry-text__link"
                  onClick={() => props.onLink({ kind: subclass.kind, key: subclass.key })}
                >
                  {subclass.name}
                </button>{" "}
                <span class="muted">({subclass.source})</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </>
  );
}

export function SubclassView(props: {
  entry: CompendiumEntry;
  find: (link: EntryLink) => CompendiumEntry | undefined;
  onLink: (link: EntryLink) => void;
}) {
  const data = () => props.entry.data as Record<string, Json>;
  const groups = () => tableGroups(data(), "subclassTableGroups");
  return (
    <>
      <Show when={groups().length > 0}>
        <ProgressionTable groups={groups()} onLink={props.onLink} />
      </Show>
      <FeatureList
        features={featureRefs(data(), "subclassFeatures")}
        find={props.find}
        onLink={props.onLink}
      />
    </>
  );
}
