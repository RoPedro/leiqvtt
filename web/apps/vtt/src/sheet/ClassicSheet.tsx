// The classic sheet (docs/TODO.md §6): the official 5e character sheet's layout, made
// clickable. Click an ability, save or skill name to roll it (the result goes to the
// chat); edit scores, the level and proficiencies in place. It only lays out what the
// shared stores give it: no rules are computed here.
//
// Three fixed columns (docs/CLASS_SHEETS.md §6.5): skills | actions | features. When the
// window is too narrow for them, the reader picks how they stack.

import type {
  SheetAbility,
  SheetAbilityValue,
  SheetCheck,
  SheetProficiency,
  SheetSkillValue,
} from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { loadChoice, save } from "../layout/persist";
import { formatSigned } from "../layout/RollBreakdown";
import { m } from "../paraglide/messages.js";
import { ActionsBox } from "./ActionsBox";
import { AlignmentPicker } from "./AlignmentPicker";
import { BackgroundPicker } from "./BackgroundPicker";
import { ClassPicker } from "./ClassPicker";
import { CombatBox } from "./CombatBox";
import { FeaturesBox } from "./FeaturesBox";
import type { FeatureStore } from "./featureStore";
import { missingPicks, ProficienciesBox } from "./ProficienciesBox";
import { RacePicker } from "./RacePicker";
import type { SheetStore } from "./sheetStore";
import { abilityName, checkName, skillName } from "./sheetText";

function errorText(code: string): string {
  switch (code) {
    case "sheet_value_invalid":
      return m.sheet_error_value();
    case "sheet_hit_points_invalid":
      return m.sheet_error_hit_points();
    case "sheet_slot_level_invalid":
      return m.sheet_error_slot_level();
    case "sheet_action_not_found":
      return m.action_editor_error_gone();
    case "forbidden":
      return m.sheet_error_forbidden();
    case "network":
      return m.import_error_network();
    default:
      return m.games_error_generic({ code });
  }
}

/** A whole number within `min`–`max` from a number field, or undefined. */
function wholeNumber(field: HTMLInputElement, min: number, max: number): number | undefined {
  const value = Number(field.value);
  return field.value.trim() !== "" && Number.isInteger(value) && value >= min && value <= max
    ? value
    : undefined;
}

function proficiencyTitle(proficiency: SheetProficiency): string | undefined {
  switch (proficiency) {
    case "expertise":
      return m.sheet_expertise();
    case "half":
      return m.sheet_half_proficiency();
    default:
      return undefined;
  }
}

/** How a narrow window arranges the columns; the first is the default. */
const STACKS = ["actions", "skills", "free"] as const;
type Stack = (typeof STACKS)[number];
const STACK_KEY = "sheet.stack";

function stackName(stack: Stack): string {
  switch (stack) {
    case "actions":
      return m.sheet_stack_actions();
    case "skills":
      return m.sheet_stack_skills();
    case "free":
      return m.sheet_stack_free();
  }
}

// One choice for every sheet in this browser.
const [stack, setStackSignal] = createSignal<Stack>(loadChoice(STACK_KEY, STACKS, "actions"));

function setStack(value: Stack): void {
  setStackSignal(value);
  save(STACK_KEY, value);
}

export function ClassicSheet(props: { store: SheetStore; features: FeatureStore }) {
  return (
    <Show
      when={props.store.sheet()}
      fallback={
        <p class="placeholder">
          {props.store.failed() ? m.sheet_load_failed() : m.sheet_loading()}
        </p>
      }
    >
      {(sheet) => {
        const canEdit = () => sheet().can_edit;
        let proficiencies: HTMLElement | undefined;
        const roll = (check: SheetCheck) => void props.store.roll(check);

        /** Commits a number field, or puts the current value back if it's out of range. */
        const commitNumber = (
          field: HTMLInputElement,
          current: number,
          min: number,
          max: number,
          send: (value: number) => void,
        ) => {
          const value = wholeNumber(field, min, max);
          if (value === undefined) {
            field.value = String(current);
            field.setCustomValidity(m.sheet_error_value());
            field.reportValidity();
            field.setCustomValidity("");
            return;
          }
          if (value !== current) send(value);
        };

        /** A check's name: a roll button for editors, plain text for everyone else. */
        const RollName = (p: { check: SheetCheck; label: string; class?: string }) => (
          <Show when={canEdit()} fallback={<span class={p.class}>{p.label}</span>}>
            <button
              type="button"
              class={["sheet-roll", p.class]}
              title={m.sheet_roll({ check: checkName(p.check) })}
              onClick={() => roll(p.check)}
            >
              {p.label}
            </button>
          </Show>
        );

        const Bubble = (p: {
          proficiency: SheetProficiency;
          name: string;
          /** Saving throws have a diamond, skills a circle. */
          save?: boolean;
          onToggle: (proficient: boolean) => void;
        }) => (
          <input
            type="checkbox"
            class={[
              "sheet-bubble",
              `sheet-bubble--${p.proficiency}`,
              { "sheet-bubble--save": p.save === true },
            ]}
            checked={p.proficiency !== "none"}
            disabled={!canEdit()}
            aria-label={m.sheet_proficient_in({ name: p.name })}
            title={proficiencyTitle(p.proficiency)}
            onChange={(event) => p.onToggle(event.currentTarget.checked)}
          />
        );

        const setSave = (ability: SheetAbility, proficient: boolean) =>
          void props.store.update({
            save_proficiencies: [{ ability, proficiency: proficient ? "proficient" : "none" }],
          });
        const setSkill = (skill: SheetSkillValue["skill"], proficiency: SheetProficiency) =>
          void props.store.update({ skill_proficiencies: [{ skill, proficiency }] });

        /** An ability with everything it governs: its saving throw, then its skills. */
        const AbilityGroup = (p: { ability: SheetAbilityValue }) => {
          const code = () => p.ability.ability;
          return (
            <div class="ability-group">
              {/* The name sits on the box's top border, like a form legend. */}
              <fieldset class="ability-box">
                <legend class="ability-box__legend">
                  <RollName
                    check={{ type: "ability", data: code() }}
                    label={abilityName(code())}
                    class="ability-box__name"
                  />
                </legend>
                <span class="ability-box__modifier">{formatSigned(p.ability.modifier)}</span>
                <input
                  class="sheet-number ability-box__score"
                  type="number"
                  min="0"
                  max="30"
                  step="1"
                  inputmode="numeric"
                  value={p.ability.score}
                  disabled={!canEdit()}
                  aria-label={m.sheet_score_of({ ability: abilityName(code()) })}
                  onChange={(event) =>
                    commitNumber(
                      event.currentTarget,
                      p.ability.score,
                      0,
                      30,
                      (score) =>
                        void props.store.update({ abilities: [{ ability: code(), score }] }),
                    )
                  }
                />
              </fieldset>
              <ul class="sheet-list">
                <li class="sheet-row sheet-row--save">
                  <Bubble
                    save
                    proficiency={p.ability.save_proficiency}
                    name={checkName({ type: "save", data: code() })}
                    onToggle={(on) => setSave(code(), on)}
                  />
                  <span class="sheet-row__bonus">{formatSigned(p.ability.save_bonus)}</span>
                  <RollName check={{ type: "save", data: code() }} label={m.sheet_save()} />
                </li>
                <For
                  each={sheet().skills.filter((s) => s.ability === code())}
                  keyed={(s: SheetSkillValue) => s.skill}
                >
                  {(s) => (
                    <li class="sheet-row">
                      <Bubble
                        proficiency={s().proficiency}
                        name={skillName(s().skill)}
                        onToggle={(on) => setSkill(s().skill, on ? "proficient" : "none")}
                      />
                      <input
                        type="checkbox"
                        class="sheet-bubble sheet-bubble--small"
                        checked={s().proficiency === "expertise"}
                        disabled={!canEdit()}
                        aria-label={m.sheet_expertise_in({ name: skillName(s().skill) })}
                        title={m.sheet_expertise()}
                        onChange={(event) =>
                          setSkill(
                            s().skill,
                            event.currentTarget.checked ? "expertise" : "proficient",
                          )
                        }
                      />
                      <span class="sheet-row__bonus">{formatSigned(s().bonus)}</span>
                      <RollName
                        check={{ type: "skill", data: s().skill }}
                        label={skillName(s().skill)}
                      />
                    </li>
                  )}
                </For>
              </ul>
            </div>
          );
        };

        const Stat = (p: { value: string; label: string }) => (
          <div class="sheet-stat">
            <span class="sheet-stat__value">{p.value}</span>
            <span class="sheet-stat__label">{p.label}</span>
          </div>
        );

        return (
          <div class="classic-sheet">
            <header class="classic-sheet__header">
              <div class="classic-sheet__identity">
                <h3 class="classic-sheet__name">{sheet().name}</h3>
                <label class="classic-sheet__level">
                  <span>{m.sheet_level()}</span>
                  <input
                    class="sheet-number sheet-number--level"
                    type="number"
                    min="1"
                    max="100"
                    step="1"
                    inputmode="numeric"
                    value={sheet().level}
                    disabled={!canEdit()}
                    onChange={(event) =>
                      commitNumber(
                        event.currentTarget,
                        sheet().level,
                        1,
                        100,
                        (level) => void props.store.update({ level }),
                      )
                    }
                  />
                </label>
              </div>
              {/* Three columns of two, each read downwards. */}
              <div class="classic-sheet__choices">
                <BackgroundPicker features={props.features} canEdit={canEdit()} />
                <AlignmentPicker
                  alignment={sheet().alignment}
                  canEdit={canEdit()}
                  onPick={(alignment) => void props.store.update({ alignment })}
                />
                <RacePicker features={props.features} canEdit={canEdit()} />
                <ClassPicker features={props.features} canEdit={canEdit()} level={sheet().level} />
              </div>
            </header>

            <Show when={props.store.error()}>
              {(code) => (
                <p class="form-error" role="alert">
                  {errorText(code())}
                </p>
              )}
            </Show>

            <Show when={canEdit() && missingPicks(props.features.list()) > 0}>
              <button
                type="button"
                class="link-button classic-sheet__missing"
                onClick={() => proficiencies?.scrollIntoView({ block: "center" })}
              >
                {m.sheet_race_choices_missing()}
              </button>
            </Show>

            {/* Shown only when the columns don't fit (styles.css). */}
            <fieldset class="classic-sheet__stacks">
              <legend class="visually-hidden">{m.sheet_stack_label()}</legend>
              <For each={STACKS}>
                {(choice) => (
                  <button
                    type="button"
                    class={["btn btn--small", { "btn--primary": stack() === choice }]}
                    aria-pressed={stack() === choice ? "true" : "false"}
                    onClick={() => setStack(choice)}
                  >
                    {stackName(choice)}
                  </button>
                )}
              </For>
            </fieldset>

            <div class={["classic-sheet__grid", `classic-sheet__grid--${stack()}`]}>
              <div class="classic-sheet__skills">
                <Stat
                  value={formatSigned(sheet().proficiency_bonus)}
                  label={m.sheet_proficiency_bonus()}
                />
                <For each={sheet().abilities} keyed={(a: SheetAbilityValue) => a.ability}>
                  {(a) => <AbilityGroup ability={a()} />}
                </For>
                <Stat
                  value={String(sheet().passive_perception)}
                  label={m.sheet_passive_perception()}
                />
                <Stat value={String(sheet().passive_insight)} label={m.sheet_passive_insight()} />
                <ProficienciesBox
                  features={props.features}
                  canEdit={canEdit()}
                  ref={(element) => {
                    proficiencies = element;
                  }}
                />
              </div>

              <div class="classic-sheet__actions">
                <CombatBox
                  store={props.store}
                  sheet={sheet()}
                  hitDie={props.features.list()?.hit_die}
                />
                <ActionsBox store={props.store} sheet={sheet()} />
              </div>

              <div class="classic-sheet__features">
                <FeaturesBox features={props.features} canEdit={canEdit()} />
              </div>
            </div>
          </div>
        );
      }}
    </Show>
  );
}
