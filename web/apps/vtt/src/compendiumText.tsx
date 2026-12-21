// Shows compendium text, which is in 5etools' format: nested entries (headings, lists,
// tables) and inline `{@tag …}` markup. Presentation only: no rules are computed here.

import type { CompendiumEntry } from "@leiqvtt/client-sdk";
import type { JSX } from "@solidjs/web";
import { createContext, For, Match, Show, Switch, useContext } from "solid-js";

/**
 * Finds an entry the server sent along with the one being shown (`included`): a feature
 * a class or another feature points at. Those are shown in place, not as a bare link.
 */
export type FindIncluded = (link: EntryLink) => CompendiumEntry | undefined;
export const IncludedContext = createContext<FindIncluded>(() => undefined);

/** Deepest nesting of features shown inside features, against reference loops. */
const INLINE_DEPTH_MAX = 8;

/** A link to another compendium entry, as `{@spell Fireball}` names it. */
export interface EntryLink {
  kind: string;
  key: string;
}

/** Tag → [entry kind, the source 5etools assumes when the tag names none]. */
const LINK_TAGS: Record<string, [string, string]> = {
  spell: ["spell", "phb"],
  item: ["item", "dmg"],
  creature: ["monster", "mm"],
  condition: ["condition", "phb"],
  disease: ["disease", "dmg"],
  status: ["status", "phb"],
  background: ["background", "phb"],
  race: ["race", "phb"],
  feat: ["feat", "phb"],
  optfeature: ["optional_feature", "phb"],
  class: ["class", "phb"],
  action: ["action", "phb"],
  skill: ["skill", "phb"],
  sense: ["sense", "phb"],
  variantrule: ["variant_rule", "dmg"],
  table: ["table", "dmg"],
  language: ["language", "phb"],
  reward: ["reward", "dmg"],
  hazard: ["hazard", "dmg"],
  trap: ["trap", "dmg"],
  object: ["object", "dmg"],
  vehicle: ["vehicle", "gos"],
  deck: ["deck", "dmg"],
  facility: ["facility", "xdmg"],
  itemMastery: ["item_mastery", "xphb"],
  itemProperty: ["item_property", "phb"],
  legroup: ["legendary_group", "mm"],
};

export type Inline =
  | { type: "text"; text: string }
  | { type: "bold" | "italic"; children: Inline[] }
  | { type: "link"; text: string; link: EntryLink }
  | { type: "term"; text: string };

/** Parses `{@tag body}` markup (nested) into pieces to show. */
export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let i = 0;
  let plain = "";
  const flush = () => {
    if (plain) out.push({ type: "text", text: plain });
    plain = "";
  };
  while (i < text.length) {
    if (text.startsWith("{@", i)) {
      const end = matchingBrace(text, i);
      if (end < 0) break;
      flush();
      const inner = text.slice(i + 2, end);
      const space = inner.indexOf(" ");
      const tag = space < 0 ? inner : inner.slice(0, space);
      const body = space < 0 ? "" : inner.slice(space + 1);
      out.push(...renderTag(tag, body));
      i = end + 1;
    } else {
      plain += text[i];
      i += 1;
    }
  }
  plain += text.slice(i);
  flush();
  return out;
}

function matchingBrace(text: string, start: number): number {
  let depth = 0;
  for (let i = start; i < text.length; i += 1) {
    if (text[i] === "{") depth += 1;
    else if (text[i] === "}") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** Splits a tag body on `|`, ignoring pipes inside nested tags. */
function parts(body: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let current = "";
  for (const char of body) {
    if (char === "{") depth += 1;
    if (char === "}") depth -= 1;
    if (char === "|" && depth === 0) {
      out.push(current);
      current = "";
    } else current += char;
  }
  out.push(current);
  return out;
}

function renderTag(tag: string, body: string): Inline[] {
  const p = parts(body);
  const first = p[0] ?? "";
  switch (tag) {
    case "b":
    case "bold":
      return [{ type: "bold", children: parseInline(body) }];
    case "i":
    case "italic":
      return [{ type: "italic", children: parseInline(body) }];
    case "h":
      return [{ type: "italic", children: [{ type: "text", text: "Hit: " }] }];
    case "hit":
      return [{ type: "term", text: first.startsWith("-") ? first : `+${first}` }];
    case "dc":
      return [{ type: "term", text: `DC ${p[1] || first}` }];
    case "recharge":
      return [{ type: "term", text: first ? `(Recharge ${first}–6)` : "(Recharge 6)" }];
    case "damage":
    case "dice":
    case "d20":
    case "scaledice":
    case "scaledamage":
      return [{ type: "term", text: tag.startsWith("scale") ? (p[2] ?? first) : p[1] || first }];
    case "atk":
    case "atkr":
      return [{ type: "italic", children: [{ type: "text", text: attackText(first) }] }];
    default: {
      const link = LINK_TAGS[tag];
      if (link) {
        const [kind, defaultSource] = link;
        const source = (p[1] || defaultSource).toLowerCase();
        const name = tag === "class" && p[3] ? p[3] : first;
        const display = p[2] || first;
        return [
          { type: "link", text: display, link: { kind, key: `${name.toLowerCase()}|${source}` } },
        ];
      }
      // Other tags ({@filter}, {@book}, {@note}, …) show their first part.
      return parseInline(first);
    }
  }
}

function attackText(code: string): string {
  const kinds: Record<string, string> = {
    mw: "Melee Weapon Attack:",
    rw: "Ranged Weapon Attack:",
    "mw,rw": "Melee or Ranged Weapon Attack:",
    ms: "Melee Spell Attack:",
    rs: "Ranged Spell Attack:",
    m: "Melee Attack Roll:",
    r: "Ranged Attack Roll:",
    "m,r": "Melee or Ranged Attack Roll:",
  };
  return kinds[code] ?? "Attack:";
}

export function InlineText(props: { text: string; onLink: (link: EntryLink) => void }) {
  return <InlineList items={parseInline(props.text)} onLink={props.onLink} />;
}

function InlineList(props: { items: Inline[]; onLink: (link: EntryLink) => void }): JSX.Element {
  return (
    <For each={props.items}>
      {(item) => (
        <Switch>
          <Match when={item.type === "text" && item}>{(t) => t().text}</Match>
          <Match when={item.type === "term" && item}>
            {(t) => <span class="entry-text__term">{t().text}</span>}
          </Match>
          <Match when={item.type === "bold" && item}>
            {(t) => (
              <strong>
                <InlineList items={t().children} onLink={props.onLink} />
              </strong>
            )}
          </Match>
          <Match when={item.type === "italic" && item}>
            {(t) => (
              <em>
                <InlineList items={t().children} onLink={props.onLink} />
              </em>
            )}
          </Match>
          <Match when={item.type === "link" && item}>
            {(t) => (
              <button type="button" class="entry-text__link" onClick={() => props.onLink(t().link)}>
                {t().text}
              </button>
            )}
          </Match>
        </Switch>
      )}
    </For>
  );
}

export type Json = unknown;

const ABILITY_NAMES: Record<string, string> = {
  str: "Strength",
  dex: "Dexterity",
  con: "Constitution",
  int: "Intelligence",
  wis: "Wisdom",
  cha: "Charisma",
};

/**
 * The spellcasting formula blocks (`abilityDc`, `abilityAttackMod`, `abilityGeneric`) as
 * [label, formula], worded like 5etools shows them. `undefined` for any other entry.
 */
export function abilityFormula(entry: Record<string, Json>): [string, string] | undefined {
  const name = typeof entry.name === "string" ? entry.name : "";
  const abilities = asArray(entry.attributes)
    .map((a) => ABILITY_NAMES[String(a)] ?? String(a))
    .join(" or ");
  switch (entry.type) {
    case "abilityDc":
      return [`${name} save DC`, `8 + your proficiency bonus + your ${abilities} modifier`];
    case "abilityAttackMod":
      return [`${name} attack modifier`, `your proficiency bonus + your ${abilities} modifier`];
    case "abilityGeneric":
      return [name, typeof entry.text === "string" ? entry.text : ""];
    default:
      return undefined;
  }
}

/**
 * A reference to another entry (`refClassFeature`, `refSubclassFeature`,
 * `refOptionalfeature`, `refFeat`, `statblock`): its name, and a link built the way the
 * importer builds keys. Blank sources default like 5etools: the class's source is PHB, a
 * feature's own source is its class's (or subclass's).
 */
export function refLink(
  entry: Record<string, Json>,
): { text: string; link: EntryLink } | undefined {
  const part = (field: string) =>
    typeof entry[field] === "string" ? (entry[field] as string).split("|") : undefined;
  const lower = (parts: string[]) => parts.join("|").toLowerCase();
  switch (entry.type) {
    case "refClassFeature": {
      const p = part("classFeature");
      if (!p) return undefined;
      const [name = "", className = "", classSource = "", level = "", source = ""] = p;
      const cls = classSource || "PHB";
      return {
        text: name,
        link: { kind: "class_feature", key: lower([name, className, cls, level, source || cls]) },
      };
    }
    case "refSubclassFeature": {
      const p = part("subclassFeature");
      if (!p) return undefined;
      const [
        name = "",
        className = "",
        classSource = "",
        short = "",
        subSource = "",
        level = "",
        source = "",
      ] = p;
      const cls = classSource || "PHB";
      const sub = subSource || "PHB";
      return {
        text: name,
        link: {
          kind: "subclass_feature",
          key: lower([name, className, cls, short, sub, level, source || sub]),
        },
      };
    }
    case "refOptionalfeature":
    case "refFeat": {
      const p = part(entry.type === "refFeat" ? "feat" : "optionalfeature");
      if (!p) return undefined;
      const [name = "", source = ""] = p;
      const kind = entry.type === "refFeat" ? "feat" : "optional_feature";
      return { text: name, link: { kind, key: lower([name, source || "PHB"]) } };
    }
    case "statblock": {
      const kinds: Record<string, string> = { creature: "monster", item: "item", spell: "spell" };
      const kind = kinds[String(entry.tag)];
      if (!kind || typeof entry.name !== "string") return undefined;
      const source = typeof entry.source === "string" ? entry.source : "MM";
      return { text: entry.name, link: { kind, key: lower([entry.name, source]) } };
    }
    default:
      return undefined;
  }
}

/** The lines of a creature's spellcasting block, as [label, spells], in reading order. */
export function spellcastingLines(block: Record<string, Json>): [string, string][] {
  const lines: [string, string][] = [];
  const join = (spells: Json) => asArray(spells).map(String).join(", ");
  if (block.will !== undefined) lines.push(["At will:", join(block.will)]);
  for (const [field, word] of [
    ["daily", "day"],
    ["rest", "rest"],
    ["weekly", "week"],
    ["monthly", "month"],
    ["yearly", "year"],
  ] as const) {
    const per = block[field];
    if (!isRecord(per)) continue;
    // Most uses first (3/day, 2/day, 1/day), as stat blocks print them.
    const counts = Object.entries(per).sort(
      ([a], [b]) => Number.parseInt(b, 10) - Number.parseInt(a, 10),
    );
    for (const [count, spells] of counts) {
      const each = count.endsWith("e");
      lines.push([`${count.replace("e", "")}/${word}${each ? " each" : ""}:`, join(spells)]);
    }
  }
  if (isRecord(block.spells)) {
    for (const [level, info] of Object.entries(block.spells)) {
      if (!isRecord(info)) continue;
      const slots = typeof info.slots === "number" ? ` (${info.slots} slots)` : "";
      const label = level === "0" ? "Cantrips (at will):" : `Level ${level}${slots}:`;
      lines.push([label, join(info.spells)]);
    }
  }
  return lines;
}

function SpellcastingBlock(props: {
  block: Record<string, Json>;
  onLink: (link: EntryLink) => void;
}) {
  return (
    <div class="entry-text__block">
      <Show when={typeof props.block.name === "string" && (props.block.name as string)}>
        {(name) => <p class="entry-text__heading">{name()}</p>}
      </Show>
      <For each={asArray(props.block.headerEntries)}>
        {(entry) => <EntryBlock entry={entry} onLink={props.onLink} depth={2} />}
      </For>
      <For each={spellcastingLines(props.block)}>
        {([label, spells]) => (
          <p class="entry-text__spells">
            <em>{label}</em> <InlineText text={spells} onLink={props.onLink} />
          </p>
        )}
      </For>
      <For each={asArray(props.block.footerEntries)}>
        {(entry) => <EntryBlock entry={entry} onLink={props.onLink} depth={2} />}
      </For>
    </div>
  );
}

export function isRecord(value: Json): value is Record<string, Json> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function asArray(value: Json): Json[] {
  return Array.isArray(value) ? value : value === undefined ? [] : [value];
}

/** One 5etools entry (a string, or an object with a `type`), recursively. */
export function EntryBlock(props: {
  entry: Json;
  onLink: (link: EntryLink) => void;
  depth?: number;
}) {
  const depth = () => props.depth ?? 0;
  const find = useContext(IncludedContext);
  const included = (ref: { link: EntryLink } | undefined) => (ref ? find(ref.link) : undefined);
  const record = () => (isRecord(props.entry) ? props.entry : null);
  const type = () => (record()?.type as string | undefined) ?? "entries";
  return (
    <Switch>
      <Match when={typeof props.entry === "string" && (props.entry as string)}>
        {(text) => (
          <p>
            <InlineText text={text()} onLink={props.onLink} />
          </p>
        )}
      </Match>
      <Match when={record() && type() === "list" && record()}>
        {(list) => (
          <ul class="entry-text__list">
            <For each={asArray(list().items)}>
              {(item) => (
                <li>
                  <ListItem item={item} onLink={props.onLink} depth={depth()} />
                </li>
              )}
            </For>
          </ul>
        )}
      </Match>
      <Match
        when={
          depth() < INLINE_DEPTH_MAX &&
          record() &&
          included(refLink(record() as Record<string, Json>))
        }
      >
        {(feature) => (
          <IncludedFeature entry={feature()} onLink={props.onLink} depth={depth() + 1} />
        )}
      </Match>
      <Match when={record() && refLink(record() as Record<string, Json>)}>
        {(ref) => (
          <p class="entry-text__ref">
            <button type="button" class="entry-text__link" onClick={() => props.onLink(ref().link)}>
              {ref().text}
            </button>
          </p>
        )}
      </Match>
      <Match when={record() && type() === "options" && record()}>
        {(options) => (
          <div class="entry-text__block">
            <Show when={typeof options().count === "number"}>
              <p class="entry-text__heading">{`Choose ${String(options().count)}:`}</p>
            </Show>
            <ul class="entry-text__list">
              <For each={asArray(options().entries)}>
                {(child) => (
                  <li>
                    <EntryInline entry={child} onLink={props.onLink} />
                  </li>
                )}
              </For>
            </ul>
          </div>
        )}
      </Match>
      <Match when={record() && type() === "spellcasting" && record()}>
        {(block) => <SpellcastingBlock block={block()} onLink={props.onLink} />}
      </Match>
      <Match when={record() && (type() === "image" || type() === "statblockInline")}>{null}</Match>
      <Match when={record() && abilityFormula(record() as Record<string, Json>)}>
        {(formula) => (
          <p class="entry-text__formula">
            <strong>{formula()[0]}</strong> ={" "}
            <InlineText text={formula()[1]} onLink={props.onLink} />
          </p>
        )}
      </Match>
      <Match when={record() && type() === "table" && record()}>
        {(table) => <EntryTable table={table()} onLink={props.onLink} />}
      </Match>
      <Match when={record() && (type() === "item" || type() === "itemSub") && record()}>
        {(item) => <ListItem item={item()} onLink={props.onLink} depth={depth()} />}
      </Match>
      <Match when={record()}>
        {(block) => (
          <div class={`entry-text__block entry-text__block--${type()}`}>
            <Show when={typeof block().name === "string" && (block().name as string)}>
              {(name) => (
                <p class="entry-text__heading" data-depth={Math.min(depth(), 2)}>
                  <InlineText text={name()} onLink={props.onLink} />
                </p>
              )}
            </Show>
            <For each={asArray(block().entries ?? block().entry ?? block().items)}>
              {(child) => <EntryBlock entry={child} onLink={props.onLink} depth={depth() + 1} />}
            </For>
            <Show when={typeof block().by === "string" && (block().by as string)}>
              {(by) => <p class="entry-text__by">— {by()}</p>}
            </Show>
          </div>
        )}
      </Match>
    </Switch>
  );
}

/** A feature shown where another entry points at it: its name, then its text. */
export function IncludedFeature(props: {
  entry: CompendiumEntry;
  onLink: (link: EntryLink) => void;
  depth: number;
}) {
  return (
    <div class="entry-text__block entry-text__feature">
      <p class="entry-text__heading" data-depth={Math.min(props.depth, 2)}>
        {props.entry.name}
      </p>
      <For each={asArray(props.entry.data.entries)}>
        {(child) => <EntryBlock entry={child} onLink={props.onLink} depth={props.depth + 1} />}
      </For>
    </div>
  );
}

function ListItem(props: { item: Json; onLink: (link: EntryLink) => void; depth: number }) {
  return (
    <Show
      when={isRecord(props.item) && (props.item as Record<string, Json>)}
      fallback={<EntryInline entry={props.item} onLink={props.onLink} />}
    >
      {(item) => (
        <>
          <Show when={typeof item().name === "string" && (item().name as string)}>
            {(name) => (
              <strong>
                <InlineText text={name()} onLink={props.onLink} />{" "}
              </strong>
            )}
          </Show>
          <For each={asArray(item().entries ?? item().entry ?? item().items)}>
            {(child) => <EntryInline entry={child} onLink={props.onLink} />}
          </For>
        </>
      )}
    </Show>
  );
}

/** An entry inside a list item or table cell: text stays inline. */
function EntryInline(props: { entry: Json; onLink: (link: EntryLink) => void }) {
  return (
    <Show
      when={typeof props.entry === "string" && (props.entry as string)}
      fallback={<EntryBlock entry={props.entry} onLink={props.onLink} depth={2} />}
    >
      {(text) => <InlineText text={text()} onLink={props.onLink} />}
    </Show>
  );
}

function cellText(cell: Json): Json {
  if (!isRecord(cell)) return cell;
  if (cell.type === "cell" && cell.entry !== undefined) return cell.entry;
  if (cell.type === "cell" && isRecord(cell.roll)) {
    const roll = cell.roll;
    if (roll.exact !== undefined) return String(roll.exact);
    return `${String(roll.min ?? "")}–${String(roll.max ?? "")}`;
  }
  return cell;
}

function EntryTable(props: { table: Record<string, Json>; onLink: (link: EntryLink) => void }) {
  return (
    <div class="entry-text__table-wrap">
      <table class="entry-text__table">
        <Show when={typeof props.table.caption === "string" && (props.table.caption as string)}>
          {(caption) => <caption>{caption()}</caption>}
        </Show>
        <Show when={asArray(props.table.colLabels).length > 0}>
          <thead>
            <tr>
              <For each={asArray(props.table.colLabels)}>
                {(label) => (
                  <th>
                    <EntryInline entry={label} onLink={props.onLink} />
                  </th>
                )}
              </For>
            </tr>
          </thead>
        </Show>
        <tbody>
          <For each={asArray(props.table.rows)}>
            {(row) => (
              <tr>
                <For each={asArray(isRecord(row) ? row.row : row)}>
                  {(cell) => (
                    <td
                      colspan={
                        isRecord(cell) && typeof cell.width === "number" ? cell.width : undefined
                      }
                    >
                      <EntryInline entry={cellText(cell)} onLink={props.onLink} />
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
