// The facts of an item that its fields hold rather than its text: what kind of item it
// is, cost, weight, damage, properties, armor class. Mundane gear (a Longsword) has no
// text at all, so without these its page would be empty. Values stay in the content's
// language like the rest of the compendium; labels are translated.

import { For, Show } from "solid-js";
import { type EntryLink, InlineText, type Json } from "./compendiumText";
import { m } from "./paraglide/messages.js";

const TYPES: Record<string, string> = {
  A: "Ammunition",
  AF: "Ammunition",
  AT: "Artisan's tools",
  EXP: "Explosive",
  FD: "Food and drink",
  G: "Adventuring gear",
  GS: "Gaming set",
  HA: "Heavy armor",
  INS: "Musical instrument",
  LA: "Light armor",
  M: "Melee weapon",
  MA: "Medium armor",
  MNT: "Mount",
  OTH: "Other",
  P: "Potion",
  R: "Ranged weapon",
  RD: "Rod",
  RG: "Ring",
  S: "Shield",
  SC: "Scroll",
  SCF: "Spellcasting focus",
  T: "Tools",
  TAH: "Tack and harness",
  TG: "Trade good",
  VEH: "Vehicle",
  WD: "Wand",
  $: "Treasure",
};

const DAMAGE: Record<string, string> = {
  A: "acid",
  B: "bludgeoning",
  C: "cold",
  F: "fire",
  I: "poison",
  L: "lightning",
  N: "necrotic",
  O: "force",
  P: "piercing",
  R: "radiant",
  S: "slashing",
  T: "thunder",
  Y: "psychic",
};

const PROPERTIES: Record<string, string> = {
  A: "Ammunition",
  AF: "Ammunition",
  BF: "Burst fire",
  F: "Finesse",
  H: "Heavy",
  L: "Light",
  LD: "Loading",
  R: "Reach",
  RLD: "Reload",
  S: "Special",
  T: "Thrown",
  "2H": "Two-handed",
  V: "Versatile",
};

/** `"M|XPHB"` → `["M", "XPHB"]`; the source is `""` when the code names none. */
function code(value: Json): [string, string] {
  const [c = "", source = ""] = String(value).split("|");
  return [c, source];
}

/** A price in copper pieces, in the largest coin that states it exactly. */
export function price(cp: number): string {
  if (cp % 100 === 0) return `${(cp / 100).toLocaleString("en-US")} gp`;
  if (cp % 10 === 0) return `${cp / 10} sp`;
  return `${cp} cp`;
}

const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** What kind of item: "Martial melee weapon", "Heavy armor", "Wondrous item, rare". */
function kindLine(data: Record<string, Json>): string {
  const [type] = code(data.type ?? "");
  let kind = TYPES[type] ?? "";
  if (typeof data.weaponCategory === "string" && (type === "M" || type === "R")) {
    kind = `${capitalize(data.weaponCategory)} ${kind.toLowerCase()}`;
  }
  if (data.wondrous === true) kind = kind ? `${kind}, wondrous item` : "Wondrous item";
  const parts = kind ? [kind] : [];
  if (typeof data.rarity === "string" && !["none", "unknown"].includes(data.rarity)) {
    parts.push(data.rarity);
  }
  let line = parts.join(", ");
  if (data.reqAttune === true) line += " (requires attunement)";
  else if (typeof data.reqAttune === "string") line += ` (requires attunement ${data.reqAttune})`;
  return line;
}

/** The item's facts as [label, text with `{@…}` tags], in reading order. */
export function itemFacts(data: Record<string, Json>): [string, string][] {
  const out: [string, string][] = [];
  const [type, typeSource] = code(data.type ?? "");
  const kind = kindLine(data);
  if (kind) out.push([m.compendium_item_kind(), kind]);
  if (typeof data.value === "number" && data.value > 0) {
    out.push([m.compendium_item_cost(), price(data.value)]);
  }
  if (typeof data.weight === "number" && data.weight > 0) {
    out.push([m.compendium_item_weight(), `${data.weight} lb.`]);
  }
  if (typeof data.dmg1 === "string") {
    const damageType = DAMAGE[String(data.dmgType ?? "")] ?? "";
    out.push([m.compendium_item_damage(), `{@damage ${data.dmg1}} ${damageType}`.trim()]);
  }
  if (typeof data.range === "string") {
    out.push([m.compendium_item_range(), `${data.range} ft.`]);
  }
  const properties = (Array.isArray(data.property) ? data.property : []).map((p) => {
    const [abbreviation, source] = code(p);
    const name = PROPERTIES[abbreviation] ?? abbreviation;
    const linked = `{@itemProperty ${abbreviation}|${source || typeSource || "PHB"}|${name}}`;
    return abbreviation === "V" && typeof data.dmg2 === "string"
      ? `${linked} ({@damage ${data.dmg2}})`
      : linked;
  });
  if (properties.length > 0) out.push([m.compendium_item_properties(), properties.join(", ")]);
  const mastery = (Array.isArray(data.mastery) ? data.mastery : []).map(
    (p) => `{@itemMastery ${String(p)}}`,
  );
  if (mastery.length > 0) out.push([m.compendium_item_mastery(), mastery.join(", ")]);
  if (typeof data.ac === "number") {
    const ac =
      type === "LA"
        ? `${data.ac} + Dex modifier`
        : type === "MA"
          ? `${data.ac} + Dex modifier (max 2)`
          : type === "S"
            ? `+${data.ac}`
            : String(data.ac);
    out.push([m.compendium_item_ac(), ac]);
  }
  if (typeof data.bonusAc === "string") out.push([m.compendium_item_ac(), `${data.bonusAc}`]);
  if (typeof data.bonusWeapon === "string") {
    out.push([m.compendium_item_bonus(), `${data.bonusWeapon} to attack and damage rolls`]);
  }
  if (data.strength !== undefined && data.strength !== null) {
    out.push([m.compendium_item_strength(), `Str ${String(data.strength)}`]);
  }
  if (data.stealth === true) out.push([m.compendium_item_stealth(), "Disadvantage"]);
  return out;
}

export function ItemFacts(props: {
  data: Record<string, Json>;
  onLink: (link: EntryLink) => void;
}) {
  return (
    <Show when={itemFacts(props.data).length > 0}>
      <dl class="compendium__basics">
        <For each={itemFacts(props.data)}>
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
    </Show>
  );
}

/**
 * The items of a group (a Holy Symbol is an amulet, an emblem or a reliquary), each a link.
 * `itemsHidden` marks groups whose text already names them.
 */
export function GroupItems(props: {
  data: Record<string, Json>;
  onLink: (link: EntryLink) => void;
}) {
  const items = () =>
    Array.isArray(props.data.items) && props.data.itemsHidden !== true
      ? props.data.items.filter((item): item is string => typeof item === "string")
      : [];
  return (
    <Show when={items().length > 0}>
      <section>
        <h4 class="compendium__section">{m.compendium_item_group_items()}</h4>
        <ul class="entry-text__list">
          <For each={items()}>
            {(item) => (
              <li>
                <InlineText text={`{@item ${item}}`} onLink={props.onLink} />
              </li>
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}
