// Translated names for proficiencies (AGENTS.md rule 12). Single weapons and tools are
// compendium content and keep the book's words, like every other entry's name.

import type { SheetGrant, SheetGrantChoice, SheetGrantKind, SheetSkill } from "@leiqvtt/client-sdk";
import { m } from "../paraglide/messages.js";
import { skillName } from "./sheetText";

const CODES: Partial<Record<SheetGrantKind, Record<string, () => string>>> = {
  armor: {
    light: m.sheet_armor_light,
    medium: m.sheet_armor_medium,
    heavy: m.sheet_armor_heavy,
    shield: m.sheet_armor_shield,
  },
  weapon: {
    simple: m.sheet_weapon_simple,
    martial: m.sheet_weapon_martial,
  },
  language: {
    abyssal: m.sheet_language_abyssal,
    aquan: m.sheet_language_aquan,
    auran: m.sheet_language_auran,
    celestial: m.sheet_language_celestial,
    common: m.sheet_language_common,
    "deep speech": m.sheet_language_deep_speech,
    draconic: m.sheet_language_draconic,
    dwarvish: m.sheet_language_dwarvish,
    elvish: m.sheet_language_elvish,
    giant: m.sheet_language_giant,
    gnomish: m.sheet_language_gnomish,
    goblin: m.sheet_language_goblin,
    halfling: m.sheet_language_halfling,
    infernal: m.sheet_language_infernal,
    orc: m.sheet_language_orc,
    primordial: m.sheet_language_primordial,
    sylvan: m.sheet_language_sylvan,
    terran: m.sheet_language_terran,
    undercommon: m.sheet_language_undercommon,
    other: m.sheet_language_other,
  },
};

export function grantName(grant: SheetGrant): string {
  if (grant.kind === "feat") return grant.name ?? grant.value;
  if (grant.kind === "skill") return skillName(grant.value as SheetSkill);
  const translated = CODES[grant.kind]?.[grant.value];
  return translated ? translated() : grant.value.charAt(0).toUpperCase() + grant.value.slice(1);
}

/** The heading over a list of proficiencies. */
export function grantKindName(kind: SheetGrantKind): string {
  switch (kind) {
    case "skill":
      return m.sheet_grant_skill();
    case "armor":
      return m.sheet_grant_armor();
    case "weapon":
      return m.sheet_grant_weapon();
    case "tool":
      return m.sheet_grant_tool();
    case "language":
      return m.sheet_grant_language();
    case "feat":
      return m.sheet_grant_feat();
  }
}

/** What one pick of a choice is: "Skill", "Tool", "Skill or tool", "Language or tool". */
export function choiceKindName(choice: SheetGrantChoice): string {
  const kind = choice.options[0]?.kind;
  if (choice.options.some((option) => option.kind !== kind)) {
    return choice.options.some((option) => option.kind === "language")
      ? m.sheet_grant_one_language_or_tool()
      : m.sheet_grant_one_mixed();
  }
  switch (kind) {
    case "armor":
      return m.sheet_grant_one_armor();
    case "weapon":
      return m.sheet_grant_one_weapon();
    case "tool":
      return m.sheet_grant_one_tool();
    case "language":
      return m.sheet_grant_one_language();
    case "feat":
      return m.sheet_grant_one_feat();
    default:
      return m.sheet_grant_skill();
  }
}
