// The attack and spell editor (docs/TODO.md §6): a floating window like a document's,
// with the fields of the Roll20-style attack form. A compendium search at the top fills
// every field from a weapon or spell; everything stays editable. Saving a new spell
// while the sheet shows Attacks switches it to Spells (and the other way round).

import {
  ApiRequestError,
  type CompendiumEntrySummary,
  type SheetAbility,
  type SheetActionAbility,
  type SheetActionDefinition,
  type SheetDamage,
  type SheetDamageType,
  type SheetLevelDice,
} from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { allEditionsChoice } from "../compendium";
import { initialValue } from "../components/initialValue";
import { FloatingWindow } from "../layout/FloatingWindow";
import { m } from "../paraglide/messages.js";
import { type ActionEditor, closeActionEditor, focusActionEditor } from "./actionEditors";
import { deleteAction, saveAction, useSheet } from "./sheetStore";
import {
  ACTION_ABILITIES,
  abilityShort,
  actionAbilityName,
  DAMAGE_TYPES,
  damageTypeName,
} from "./sheetText";

const ABILITIES: readonly SheetAbility[] = ["str", "dex", "con", "int", "wis", "cha"];
const SEARCH_DELAY_MS = 250;
const SEARCH_LIMIT = 8;

function errorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "sheet_action_invalid":
      return m.action_editor_error_invalid();
    case "sheet_action_not_found":
      return m.action_editor_error_gone();
    case "compendium_entry_not_actionable":
      return m.action_editor_error_not_actionable();
    case "forbidden":
      return m.sheet_error_forbidden();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

/** A blank action of `kind`, with the attack and first damage part switched on. */
export function blankAction(kind: SheetActionDefinition["kind"]): SheetActionDefinition {
  const spell = kind === "spell";
  return {
    kind,
    name: "",
    attack: {
      ability: spell ? "spellcasting" : "str",
      proficient: true,
      bonus: 0,
      crit_threshold: 20,
    },
    damage: [blankDamage(spell ? "none" : "str")],
    range: "",
    description: "",
    ...(spell ? { spell_level: 0 } : {}),
  };
}

function blankDamage(ability: SheetActionAbility): SheetDamage {
  return {
    dice: "",
    ability,
    bonus: 0,
    crit_dice: "",
    level_dice: [],
    upcast_dice: "",
  };
}

/** "1: 1d10, 5: 2d10" ⇄ level dice. Unreadable pieces are skipped. */
export function levelDiceText(levels: SheetLevelDice[]): string {
  return levels.map((l) => `${l.level}: ${l.dice}`).join(", ");
}

export function parseLevelDice(text: string): SheetLevelDice[] {
  return text
    .split(/[,;]/)
    .map((piece) => piece.split(":"))
    .filter((pair) => pair.length === 2)
    .map(([level, dice]) => ({ level: Number(level?.trim()), dice: (dice ?? "").trim() }))
    .filter((l) => Number.isInteger(l.level) && l.level >= 1 && l.dice !== "")
    .sort((a, b) => a.level - b.level);
}

/** Reads the form back into a definition. */
export function readForm(
  form: HTMLFormElement,
  base: SheetActionDefinition,
  on: { attack: boolean; damage: [boolean, boolean]; save: boolean },
): SheetActionDefinition {
  const data = new FormData(form);
  const text = (name: string) => String(data.get(name) ?? "").trim();
  const number = (name: string, fallback = 0) => {
    const value = Number(text(name));
    return text(name) !== "" && Number.isFinite(value) ? Math.trunc(value) : fallback;
  };
  const spell = base.kind === "spell";
  const damage: SheetDamage[] = [];
  for (const i of [0, 1] as const) {
    if (!on.damage[i]) continue;
    const type = text(`damage${i}_type`);
    damage.push({
      dice: text(`damage${i}_dice`),
      ability: (text(`damage${i}_ability`) || "none") as SheetActionAbility,
      bonus: number(`damage${i}_bonus`),
      ...(type ? { damage_type: type as SheetDamageType } : {}),
      crit_dice: text(`damage${i}_crit`),
      level_dice: spell ? parseLevelDice(text(`damage${i}_levels`)) : [],
      upcast_dice: spell ? text(`damage${i}_upcast`) : "",
    });
  }
  const definition: SheetActionDefinition = {
    kind: base.kind,
    name: text("name"),
    damage,
    range: text("range"),
    description: String(data.get("description") ?? ""),
  };
  if (on.attack) {
    definition.attack = {
      ability: (text("attack_ability") || "none") as SheetActionAbility,
      proficient: data.get("attack_proficient") !== null,
      bonus: number("attack_bonus"),
      crit_threshold: number("attack_crit", 20),
    };
  }
  if (on.save) {
    definition.save = {
      ability: (text("save_ability") || "dex") as SheetAbility,
      dc:
        text("save_dc_kind") === "fixed"
          ? { type: "fixed", data: number("save_dc", 10) }
          : { type: "spellcasting" },
      half_on_success: data.get("save_half") !== null,
      effect: text("save_effect"),
    };
  }
  if (spell) definition.spell_level = number("spell_level");
  if (base.source) definition.source = base.source;
  return definition;
}

export function ActionEditorWindow(props: { editor: ActionEditor }) {
  const editor = props.editor;
  const store = useSheet(editor.gameId, editor.documentId);
  const existing = () =>
    editor.actionId === undefined
      ? undefined
      : store.sheet()?.actions.find((action) => action.id === editor.actionId);
  /** The definition the form starts from; replaced when the compendium fills it in. */
  const [start, setStart] = createSignal<SheetActionDefinition | undefined>(
    editor.actionId === undefined ? blankAction(editor.kind) : undefined,
  );
  const [filled, setFilled] = createSignal<string | undefined>();
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);
  const [confirming, setConfirming] = createSignal(false);

  // An existing action's definition, once its sheet arrives.
  const initial = () => start() ?? existing()?.definition;
  const title = () => {
    const name = existing()?.definition.name;
    if (name) return m.sheet_actions_edit_one({ name });
    return editor.kind === "spell" ? m.action_editor_new_spell() : m.action_editor_new_attack();
  };
  const close = () => closeActionEditor(editor.key);

  const fill = async (entry: CompendiumEntrySummary) => {
    setError(undefined);
    try {
      const draft = await api.draftSheetAction(editor.gameId, editor.documentId, {
        kind: entry.kind,
        key: entry.key,
        all_editions: allEditionsChoice(),
      });
      // Keep the tab the editor was opened for.
      setStart({ ...draft, kind: editor.kind });
      setFilled(entry.name);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const remove = async () => {
    if (editor.actionId === undefined) return;
    setBusy(true);
    try {
      await deleteAction(editor.gameId, editor.documentId, editor.actionId);
      close();
    } catch (e) {
      setError(errorText(e));
      setConfirming(false);
    } finally {
      setBusy(false);
    }
  };

  return (
    <FloatingWindow
      title={title()}
      size={{ w: 440, h: 600 }}
      z={editor.z}
      class="action-editor"
      onFocus={() => focusActionEditor(editor.key)}
      onClose={close}
    >
      <div class="doc-window__body">
        <CompendiumFill gameId={editor.gameId} kind={editor.kind} onPick={(e) => void fill(e)} />
        <Show when={filled()}>
          {(name) => (
            <p class="field__hint" role="status">
              {m.action_editor_filled({ name: name() })}
            </p>
          )}
        </Show>
        <Show
          when={initial()}
          keyed
          fallback={
            <p class="muted">
              {editor.actionId !== undefined && store.sheet() && !existing()
                ? m.action_editor_error_gone()
                : m.sheet_loading()}
            </p>
          }
        >
          {(definition) => (
            <ActionForm
              definition={definition}
              busy={busy()}
              error={error()}
              canDelete={editor.actionId !== undefined}
              confirming={confirming()}
              onDelete={() => (confirming() ? void remove() : setConfirming(true))}
              onCancelDelete={() => setConfirming(false)}
              onCancel={close}
              onSubmit={async (definitionToSave) => {
                if (busy()) return;
                setBusy(true);
                setError(undefined);
                try {
                  await saveAction(
                    editor.gameId,
                    editor.documentId,
                    editor.actionId,
                    definitionToSave,
                  );
                  close();
                } catch (e) {
                  setError(errorText(e));
                } finally {
                  setBusy(false);
                }
              }}
            />
          )}
        </Show>
      </div>
    </FloatingWindow>
  );
}

/** The compendium search: weapons for attacks, spells for spells. */
function CompendiumFill(props: {
  gameId: string;
  kind: SheetActionDefinition["kind"];
  onPick: (entry: CompendiumEntrySummary) => void;
}) {
  const [results, setResults] = createSignal<CompendiumEntrySummary[] | undefined>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  onSettled(() => () => clearTimeout(timer));

  const search = (text: string) => {
    clearTimeout(timer);
    if (text.trim().length < 2) {
      setResults(undefined);
      return;
    }
    timer = setTimeout(async () => {
      try {
        const page = await api.compendiumSearch(props.gameId, {
          q: text.trim(),
          kinds: [props.kind === "spell" ? "spell" : "item"],
          allEditions: allEditionsChoice(),
          limit: SEARCH_LIMIT,
        });
        setResults(page.entries);
      } catch {
        setResults([]);
      }
    }, SEARCH_DELAY_MS);
  };

  return (
    <div class="action-editor__search">
      <label class="field">
        <span class="field__label">{m.action_editor_search()}</span>
        <input
          type="search"
          placeholder={
            props.kind === "spell"
              ? m.action_editor_search_placeholder_spell()
              : m.action_editor_search_placeholder_attack()
          }
          onInput={(event) => search(event.currentTarget.value)}
        />
      </label>
      <Show when={results()}>
        {(list) => (
          <ul class="action-editor__results">
            <For each={list()} fallback={<li class="muted">{m.action_editor_search_none()}</li>}>
              {(entry) => (
                <li>
                  <button
                    type="button"
                    class="action-editor__result"
                    onClick={() => {
                      setResults(undefined);
                      props.onPick(entry);
                    }}
                  >
                    {entry.name} <span class="muted">({entry.source})</span>
                  </button>
                </li>
              )}
            </For>
          </ul>
        )}
      </Show>
    </div>
  );
}

function AbilityField(props: { name: string; value: SheetActionAbility }) {
  return (
    <label class="field">
      <span class="field__label">{m.action_editor_ability()}</span>
      <select name={props.name}>
        <For each={ACTION_ABILITIES}>
          {(choice) => (
            <option value={choice} selected={choice === props.value}>
              {actionAbilityName(choice)}
            </option>
          )}
        </For>
      </select>
    </label>
  );
}

function ActionForm(props: {
  definition: SheetActionDefinition;
  busy: boolean;
  error: string | undefined;
  canDelete: boolean;
  confirming: boolean;
  onDelete: () => void;
  onCancelDelete: () => void;
  onCancel: () => void;
  onSubmit: (definition: SheetActionDefinition) => void;
}) {
  const d = props.definition;
  const spell = d.kind === "spell";
  const [attackOn, setAttackOn] = createSignal(d.attack !== undefined);
  const [damageOn, setDamageOn] = createSignal<[boolean, boolean]>([
    d.damage.length > 0,
    d.damage.length > 1,
  ]);
  const [saveOn, setSaveOn] = createSignal(d.save !== undefined);
  const [spellLevel, setSpellLevel] = createSignal(d.spell_level ?? 0);
  const [dcKind, setDcKind] = createSignal(d.save?.dc.type ?? "spellcasting");
  const attack = d.attack ?? blankAction(d.kind).attack;
  const damageAt = (i: 0 | 1) => d.damage[i] ?? blankDamage(i === 0 && !spell ? "str" : "none");
  const save = d.save;

  const Toggle = (p: { checked: boolean; onChange: (on: boolean) => void; label: string }) => (
    <label class="action-editor__toggle">
      <input
        type="checkbox"
        checked={p.checked}
        onChange={(event) => p.onChange(event.currentTarget.checked)}
      />
      <span>{p.label}</span>
    </label>
  );

  const DamageFields = (p: { index: 0 | 1 }) => {
    const part = damageAt(p.index);
    const prefix = `damage${p.index}_`;
    return (
      <fieldset class="action-editor__group">
        <legend>
          <Toggle
            checked={damageOn()[p.index]}
            label={m.action_editor_damage({ n: p.index + 1 })}
            onChange={(on) => {
              const next: [boolean, boolean] = [...damageOn()];
              next[p.index] = on;
              setDamageOn(next);
            }}
          />
        </legend>
        <div class="action-editor__fields" hidden={!damageOn()[p.index]}>
          <div class="action-editor__line">
            <label class="field field--grow">
              <span class="field__label">{m.action_editor_dice()}</span>
              <input
                name={`${prefix}dice`}
                type="text"
                maxlength={100}
                ref={initialValue(part.dice)}
              />
            </label>
            <span class="action-editor__plus" aria-hidden="true">
              +
            </span>
            <AbilityField name={`${prefix}ability`} value={part.ability} />
            <span class="action-editor__plus" aria-hidden="true">
              +
            </span>
            <label class="field field--narrow">
              <span class="field__label">{m.action_editor_bonus()}</span>
              <input
                name={`${prefix}bonus`}
                type="number"
                min="-100"
                max="100"
                step="1"
                ref={initialValue(String(part.bonus))}
              />
            </label>
          </div>
          <div class="action-editor__line">
            <label class="field">
              <span class="field__label">{m.action_editor_damage_type()}</span>
              <select name={`${prefix}type`}>
                <option value="" selected={part.damage_type === undefined}>
                  {m.action_editor_type_none()}
                </option>
                <For each={DAMAGE_TYPES}>
                  {(type) => (
                    <option value={type} selected={type === part.damage_type}>
                      {damageTypeName(type)}
                    </option>
                  )}
                </For>
              </select>
            </label>
            <label class="field field--grow">
              <span class="field__label">{m.action_editor_crit_dice()}</span>
              <input
                name={`${prefix}crit`}
                type="text"
                maxlength={100}
                ref={initialValue(part.crit_dice)}
              />
            </label>
          </div>
          <Show when={spell}>
            <div class="action-editor__line" hidden={spellLevel() !== 0}>
              <label class="field field--grow">
                <span class="field__label">{m.action_editor_level_dice()}</span>
                <input
                  name={`${prefix}levels`}
                  type="text"
                  maxlength={200}
                  ref={initialValue(levelDiceText(part.level_dice))}
                />
                <span class="field__hint">{m.action_editor_level_dice_hint()}</span>
              </label>
            </div>
            <div class="action-editor__line" hidden={spellLevel() === 0}>
              <label class="field field--grow">
                <span class="field__label">{m.action_editor_upcast_dice()}</span>
                <input
                  name={`${prefix}upcast`}
                  type="text"
                  maxlength={100}
                  ref={initialValue(part.upcast_dice)}
                />
              </label>
            </div>
          </Show>
        </div>
      </fieldset>
    );
  };

  return (
    <form
      class="form action-editor__form"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit(
          readForm(event.currentTarget, d, {
            attack: attackOn(),
            damage: damageOn(),
            save: saveOn(),
          }),
        );
      }}
    >
      <div class="action-editor__line">
        <label class="field field--grow">
          <span class="field__label">{m.action_editor_name()}</span>
          <input name="name" type="text" required maxlength={100} ref={initialValue(d.name)} />
        </label>
        <Show when={spell}>
          <label class="field">
            <span class="field__label">{m.action_editor_spell_level()}</span>
            <select
              name="spell_level"
              onChange={(event) => setSpellLevel(Number(event.currentTarget.value))}
            >
              <For each={[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]}>
                {(level) => (
                  <option value={level} selected={level === (d.spell_level ?? 0)}>
                    {level === 0 ? m.sheet_cantrip() : String(level)}
                  </option>
                )}
              </For>
            </select>
          </label>
        </Show>
      </div>

      <fieldset class="action-editor__group">
        <legend>
          <Toggle checked={attackOn()} onChange={setAttackOn} label={m.action_editor_attack()} />
        </legend>
        <div class="action-editor__fields" hidden={!attackOn()}>
          <div class="action-editor__line">
            <AbilityField name="attack_ability" value={attack?.ability ?? "none"} />
            <label class="action-editor__toggle">
              <input
                name="attack_proficient"
                type="checkbox"
                checked={attack?.proficient ?? true}
              />
              <span>{m.action_editor_proficient()}</span>
            </label>
          </div>
          <div class="action-editor__line">
            <label class="field field--narrow">
              <span class="field__label">{m.action_editor_magic_bonus()}</span>
              <input
                name="attack_bonus"
                type="number"
                min="-100"
                max="100"
                step="1"
                ref={initialValue(String(attack?.bonus ?? 0))}
              />
            </label>
            <label class="field field--narrow">
              <span class="field__label">{m.action_editor_crit_range()}</span>
              <input
                name="attack_crit"
                type="number"
                min="2"
                max="20"
                step="1"
                ref={initialValue(String(attack?.crit_threshold ?? 20))}
              />
            </label>
          </div>
        </div>
      </fieldset>

      <DamageFields index={0} />
      <DamageFields index={1} />

      <fieldset class="action-editor__group">
        <legend>
          <Toggle checked={saveOn()} onChange={setSaveOn} label={m.action_editor_save()} />
        </legend>
        <div class="action-editor__fields" hidden={!saveOn()}>
          <div class="action-editor__line">
            <label class="field">
              <span class="field__label">{m.action_editor_ability()}</span>
              <select name="save_ability">
                <For each={ABILITIES}>
                  {(ability) => (
                    <option value={ability} selected={ability === (save?.ability ?? "dex")}>
                      {abilityShort(ability)}
                    </option>
                  )}
                </For>
              </select>
            </label>
            <label class="field">
              <span class="field__label">{m.action_editor_save_dc()}</span>
              <select
                name="save_dc_kind"
                onChange={(event) =>
                  setDcKind(event.currentTarget.value === "fixed" ? "fixed" : "spellcasting")
                }
              >
                <option value="spellcasting" selected={dcKind() === "spellcasting"}>
                  {m.action_editor_save_dc_spell()}
                </option>
                <option value="fixed" selected={dcKind() === "fixed"}>
                  {m.action_editor_save_dc_fixed()}
                </option>
              </select>
            </label>
            <label class="field field--narrow" hidden={dcKind() !== "fixed"}>
              <span class="field__label">{m.action_editor_save_dc()}</span>
              <input
                name="save_dc"
                type="number"
                min="1"
                max="100"
                step="1"
                ref={initialValue(String(save?.dc.type === "fixed" ? save.dc.data : 13))}
              />
            </label>
          </div>
          <label class="action-editor__toggle">
            <input name="save_half" type="checkbox" checked={save?.half_on_success ?? false} />
            <span>{m.action_editor_half()}</span>
          </label>
          <label class="field">
            <span class="field__label">{m.action_editor_effect()}</span>
            <input
              name="save_effect"
              type="text"
              maxlength={100}
              ref={initialValue(save?.effect ?? "")}
            />
          </label>
        </div>
      </fieldset>

      <label class="field">
        <span class="field__label">{m.action_editor_range()}</span>
        <input name="range" type="text" maxlength={100} ref={initialValue(d.range)} />
      </label>
      <label class="field">
        <span class="field__label">{m.action_editor_description()}</span>
        <textarea name="description" rows="4" ref={initialValue(d.description)} />
      </label>

      <Show when={props.error}>
        <p class="form-error" role="alert">
          {props.error}
        </p>
      </Show>

      <div class="action-editor__buttons">
        <Show when={props.canDelete}>
          <Show
            when={props.confirming}
            fallback={
              <button
                type="button"
                class="btn btn--small btn--danger"
                disabled={props.busy}
                onClick={() => props.onDelete()}
              >
                {m.action_editor_delete()}
              </button>
            }
          >
            <span class="action-editor__confirm" role="alert">
              {m.action_editor_delete_confirm({ name: d.name })}
            </span>
            <button
              type="button"
              class="btn btn--small btn--danger"
              disabled={props.busy}
              onClick={() => props.onDelete()}
            >
              {m.action_editor_delete()}
            </button>
            <button type="button" class="btn btn--small" onClick={() => props.onCancelDelete()}>
              {m.action_editor_cancel()}
            </button>
          </Show>
        </Show>
        <span class="action-editor__spacer" />
        <button type="button" class="btn btn--small" onClick={() => props.onCancel()}>
          {m.action_editor_cancel()}
        </button>
        <button type="submit" class="btn btn--small btn--primary" disabled={props.busy}>
          {m.action_editor_save_button()}
        </button>
      </div>
    </form>
  );
}
