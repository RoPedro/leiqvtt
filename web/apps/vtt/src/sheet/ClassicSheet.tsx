// The classic sheet (docs/TODO.md §6): the official 5e character sheet's layout, made
// clickable. Click an ability, save or skill name to roll it (the result goes to the
// chat); edit scores, the level and proficiencies in place. It only lays out what the
// shared sheet store gives it: no rules are computed here.

import type {
  SheetAbility,
  SheetAbilityValue,
  SheetCheck,
  SheetProficiency,
  SheetSkillValue,
} from "@leiqvtt/client-sdk";
import { For, Show } from "solid-js";
import { formatSigned } from "../layout/RollBreakdown";
import { m } from "../paraglide/messages.js";
import { ActionsBox } from "./ActionsBox";
import type { SheetStore } from "./sheetStore";
import { abilityName, abilityShort, checkName, skillName } from "./sheetText";

function errorText(code: string): string {
  switch (code) {
    case "sheet_value_invalid":
      return m.sheet_error_value();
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

export function ClassicSheet(props: { store: SheetStore }) {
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
          onToggle: (proficient: boolean) => void;
        }) => (
          <input
            type="checkbox"
            class={["sheet-bubble", `sheet-bubble--${p.proficiency}`]}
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
        const setSkill = (skill: SheetSkillValue["skill"], proficient: boolean) =>
          void props.store.update({
            skill_proficiencies: [{ skill, proficiency: proficient ? "proficient" : "none" }],
          });

        return (
          <div class="classic-sheet">
            <header class="classic-sheet__header">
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
            </header>

            <Show when={props.store.error()}>
              {(code) => (
                <p class="form-error" role="alert">
                  {errorText(code())}
                </p>
              )}
            </Show>

            <div class="classic-sheet__grid">
              <div class="classic-sheet__abilities">
                <For each={sheet().abilities} keyed={(a: SheetAbilityValue) => a.ability}>
                  {(a) => (
                    // The name sits on the box's top border, like a form legend.
                    <fieldset class="ability-box">
                      <legend class="ability-box__legend">
                        <RollName
                          check={{ type: "ability", data: a().ability }}
                          label={abilityName(a().ability)}
                          class="ability-box__name"
                        />
                      </legend>
                      <span class="ability-box__modifier">{formatSigned(a().modifier)}</span>
                      <input
                        class="sheet-number ability-box__score"
                        type="number"
                        min="0"
                        max="30"
                        step="1"
                        inputmode="numeric"
                        value={a().score}
                        disabled={!canEdit()}
                        aria-label={m.sheet_score_of({ ability: abilityName(a().ability) })}
                        onChange={(event) =>
                          commitNumber(
                            event.currentTarget,
                            a().score,
                            0,
                            30,
                            (score) =>
                              void props.store.update({
                                abilities: [{ ability: a().ability, score }],
                              }),
                          )
                        }
                      />
                    </fieldset>
                  )}
                </For>
              </div>

              <div class="classic-sheet__checks">
                <div class="sheet-stat">
                  <span class="sheet-stat__value">{formatSigned(sheet().proficiency_bonus)}</span>
                  <span class="sheet-stat__label">{m.sheet_proficiency_bonus()}</span>
                </div>

                <section class="sheet-panel">
                  <ul class="sheet-list">
                    <For each={sheet().abilities} keyed={(a: SheetAbilityValue) => a.ability}>
                      {(a) => (
                        <li class="sheet-row">
                          <Bubble
                            proficiency={a().save_proficiency}
                            name={checkName({ type: "save", data: a().ability })}
                            onToggle={(on) => setSave(a().ability, on)}
                          />
                          <span class="sheet-row__bonus">{formatSigned(a().save_bonus)}</span>
                          <RollName
                            check={{ type: "save", data: a().ability }}
                            label={abilityName(a().ability)}
                          />
                        </li>
                      )}
                    </For>
                  </ul>
                  <h4 class="sheet-panel__title">{m.sheet_saving_throws()}</h4>
                </section>

                <section class="sheet-panel">
                  <ul class="sheet-list">
                    <For each={sheet().skills} keyed={(s: SheetSkillValue) => s.skill}>
                      {(s) => (
                        <li class="sheet-row">
                          <Bubble
                            proficiency={s().proficiency}
                            name={skillName(s().skill)}
                            onToggle={(on) => setSkill(s().skill, on)}
                          />
                          <span class="sheet-row__bonus">{formatSigned(s().bonus)}</span>
                          <RollName
                            check={{ type: "skill", data: s().skill }}
                            label={skillName(s().skill)}
                          />
                          <span class="sheet-row__ability">({abilityShort(s().ability)})</span>
                        </li>
                      )}
                    </For>
                  </ul>
                  <h4 class="sheet-panel__title">{m.sheet_skills()}</h4>
                </section>
              </div>

              <div class="classic-sheet__combat">
                <div class="sheet-shield">
                  <span class="sheet-shield__value">{formatSigned(sheet().initiative)}</span>
                  <span class="sheet-shield__label">{m.sheet_initiative()}</span>
                </div>
              </div>

              <div class="sheet-stat classic-sheet__passive">
                <span class="sheet-stat__value">{sheet().passive_perception}</span>
                <span class="sheet-stat__label">{m.sheet_passive_perception()}</span>
              </div>

              <ActionsBox store={props.store} sheet={sheet()} />
            </div>
          </div>
        );
      }}
    </Show>
  );
}
