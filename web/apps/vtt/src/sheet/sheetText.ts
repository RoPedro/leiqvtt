// Translated names for sheet codes (abilities, skills, checks). The server sends codes;
// the client translates them (AGENTS.md rule 12).

import type {
  SheetAbility,
  SheetActionAbility,
  SheetCheck,
  SheetDamageType,
  SheetSkill,
} from "@leiqvtt/client-sdk";
import { m } from "../paraglide/messages.js";

export function abilityName(ability: SheetAbility): string {
  switch (ability) {
    case "str":
      return m.sheet_ability_str();
    case "dex":
      return m.sheet_ability_dex();
    case "con":
      return m.sheet_ability_con();
    case "int":
      return m.sheet_ability_int();
    case "wis":
      return m.sheet_ability_wis();
    case "cha":
      return m.sheet_ability_cha();
  }
}

export function abilityShort(ability: SheetAbility): string {
  switch (ability) {
    case "str":
      return m.sheet_ability_short_str();
    case "dex":
      return m.sheet_ability_short_dex();
    case "con":
      return m.sheet_ability_short_con();
    case "int":
      return m.sheet_ability_short_int();
    case "wis":
      return m.sheet_ability_short_wis();
    case "cha":
      return m.sheet_ability_short_cha();
  }
}

export function skillName(skill: SheetSkill): string {
  switch (skill) {
    case "acrobatics":
      return m.sheet_skill_acrobatics();
    case "animal_handling":
      return m.sheet_skill_animal_handling();
    case "arcana":
      return m.sheet_skill_arcana();
    case "athletics":
      return m.sheet_skill_athletics();
    case "deception":
      return m.sheet_skill_deception();
    case "history":
      return m.sheet_skill_history();
    case "insight":
      return m.sheet_skill_insight();
    case "intimidation":
      return m.sheet_skill_intimidation();
    case "investigation":
      return m.sheet_skill_investigation();
    case "medicine":
      return m.sheet_skill_medicine();
    case "nature":
      return m.sheet_skill_nature();
    case "perception":
      return m.sheet_skill_perception();
    case "performance":
      return m.sheet_skill_performance();
    case "persuasion":
      return m.sheet_skill_persuasion();
    case "religion":
      return m.sheet_skill_religion();
    case "sleight_of_hand":
      return m.sheet_skill_sleight_of_hand();
    case "stealth":
      return m.sheet_skill_stealth();
    case "survival":
      return m.sheet_skill_survival();
  }
}

/** "Athletics", "Strength check", "Wisdom saving throw". */
export function checkName(check: SheetCheck): string {
  switch (check.type) {
    case "ability":
      return m.sheet_check_ability({ ability: abilityName(check.data) });
    case "save":
      return m.sheet_check_save({ ability: abilityName(check.data) });
    case "skill":
      return skillName(check.data);
    case "death_save":
      return m.sheet_death_saves();
  }
}

export const DAMAGE_TYPES: readonly SheetDamageType[] = [
  "acid",
  "bludgeoning",
  "cold",
  "fire",
  "force",
  "lightning",
  "necrotic",
  "piercing",
  "poison",
  "psychic",
  "radiant",
  "slashing",
  "thunder",
];

export function damageTypeName(type: SheetDamageType): string {
  switch (type) {
    case "acid":
      return m.sheet_damage_acid();
    case "bludgeoning":
      return m.sheet_damage_bludgeoning();
    case "cold":
      return m.sheet_damage_cold();
    case "fire":
      return m.sheet_damage_fire();
    case "force":
      return m.sheet_damage_force();
    case "lightning":
      return m.sheet_damage_lightning();
    case "necrotic":
      return m.sheet_damage_necrotic();
    case "piercing":
      return m.sheet_damage_piercing();
    case "poison":
      return m.sheet_damage_poison();
    case "psychic":
      return m.sheet_damage_psychic();
    case "radiant":
      return m.sheet_damage_radiant();
    case "slashing":
      return m.sheet_damage_slashing();
    case "thunder":
      return m.sheet_damage_thunder();
  }
}

export const ACTION_ABILITIES: readonly SheetActionAbility[] = [
  "none",
  "str",
  "dex",
  "con",
  "int",
  "wis",
  "cha",
  "finesse",
  "spellcasting",
];

/** What an attack or damage part adds: "STR", "Finesse (STR or DEX)", "Spellcasting". */
export function actionAbilityName(choice: SheetActionAbility): string {
  switch (choice) {
    case "none":
      return m.sheet_action_ability_none();
    case "finesse":
      return m.sheet_action_ability_finesse();
    case "spellcasting":
      return m.sheet_action_ability_spellcasting();
    default:
      return abilityShort(choice);
  }
}
