// The classic sheet's "Attacks & Spellcasting" box (docs/TODO.md §6), split into an
// Attacks tab and a Spells tab. Click a name to roll it (attack first, then damage);
// in edit mode a click opens its editor instead. Every number comes from the server.

import type {
  Sheet,
  SheetAbility,
  SheetAction,
  SheetActionKind,
  SheetDamageType,
} from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { EditIcon, StaffIcon, SwordIcon } from "../layout/icons";
import { formatSigned } from "../layout/RollBreakdown";
import { m } from "../paraglide/messages.js";
import { openActionEditor } from "./actionEditors";
import { actionTab, type SheetStore, showActionTab } from "./sheetStore";
import { abilityShort, damageTypeName } from "./sheetText";

const ABILITIES: readonly SheetAbility[] = ["str", "dex", "con", "int", "wis", "cha"];
const SPELL_LEVEL_MAX = 9;

/** "+7", "DC 13 DEX", or both for an attack that also forces a save. */
export function attackText(action: SheetAction): string {
  const parts: string[] = [];
  if (action.attack_bonus !== undefined) parts.push(formatSigned(action.attack_bonus));
  const save = action.definition.save;
  if (action.save_dc !== undefined && save) {
    parts.push(
      m.sheet_actions_dc_ability({ dc: action.save_dc, ability: abilityShort(save.ability) }),
    );
  }
  return parts.join(" · ");
}

/** "1d8 + 4 Slashing", parts joined with "+" (Meteor Swarm: fire + bludgeoning). */
export function damageText(action: SheetAction): string {
  return action.definition.damage
    .map((part, index) => {
      const formula = action.damage_formulas[index] ?? part.dice;
      const type: SheetDamageType | undefined = part.damage_type;
      return type ? `${formula} ${damageTypeName(type)}` : (formula ?? "");
    })
    .filter((text) => text !== "")
    .join(" + ");
}

/** Whether rolling asks for a spell slot: a leveled spell whose damage grows with it. */
function asksForSlot(action: SheetAction): boolean {
  const level = action.definition.spell_level ?? 0;
  return (
    action.definition.kind === "spell" &&
    level >= 1 &&
    level < SPELL_LEVEL_MAX &&
    action.definition.damage.some((part) => part.upcast_dice.trim() !== "")
  );
}

export function ActionsBox(props: { store: SheetStore; sheet: Sheet }) {
  const tab = () => actionTab(props.sheet.document_id);
  const [editing, setEditing] = createSignal(false);
  const [newOpen, setNewOpen] = createSignal(false);
  /** The spell whose slot level is being picked. */
  const [picking, setPicking] = createSignal<string | undefined>();
  const canEdit = () => props.sheet.can_edit;
  const listed = () => props.sheet.actions.filter((action) => action.definition.kind === tab());

  const create = (kind: SheetActionKind) => {
    setNewOpen(false);
    openActionEditor({
      gameId: props.store.gameId,
      documentId: props.sheet.document_id,
      kind,
    });
  };

  const activate = (action: SheetAction) => {
    if (editing()) {
      openActionEditor({
        gameId: props.store.gameId,
        documentId: props.sheet.document_id,
        kind: action.definition.kind,
        actionId: action.id,
      });
      return;
    }
    if (asksForSlot(action)) {
      setPicking(picking() === action.id ? undefined : action.id);
      return;
    }
    void props.store.rollAction(action.id);
  };

  const TabButton = (p: { kind: SheetActionKind }) => (
    <button
      type="button"
      role="tab"
      class="actions-box__tab"
      aria-selected={tab() === p.kind ? "true" : "false"}
      onClick={() => showActionTab(props.sheet.document_id, p.kind)}
    >
      {/* The icons sit on the outer sides: <sword> Attacks | Spells <staff>. */}
      <Show when={p.kind === "attack"} fallback={<span>{m.sheet_actions_spells()}</span>}>
        <SwordIcon />
        <span>{m.sheet_actions_attacks()}</span>
      </Show>
      <Show when={p.kind === "spell"}>
        <StaffIcon />
      </Show>
    </button>
  );

  return (
    <section class={["sheet-panel actions-box", { "actions-box--editing": editing() }]}>
      <div class="actions-box__tabs" role="tablist">
        <TabButton kind="attack" />
        <span class="actions-box__divider" aria-hidden="true">
          |
        </span>
        <TabButton kind="spell" />
      </div>
      <label class="actions-box__auto">
        <input
          type="checkbox"
          checked={props.sheet.auto_damage}
          disabled={!canEdit()}
          onChange={(event) =>
            void props.store.update({ auto_damage: event.currentTarget.checked })
          }
        />
        <span>{m.sheet_actions_auto_damage()}</span>
      </label>

      <Show when={tab() === "spell"}>
        <div class="actions-box__casting">
          <label class="actions-box__casting-ability">
            <span>{m.sheet_spellcasting_ability()}</span>
            <select
              disabled={!canEdit()}
              onChange={(event) => {
                const value = event.currentTarget.value as SheetAbility;
                if (value) void props.store.update({ spellcasting_ability: value });
              }}
            >
              <Show when={props.sheet.spellcasting_ability === undefined}>
                <option value="" selected>
                  {m.sheet_action_ability_none()}
                </option>
              </Show>
              <For each={ABILITIES}>
                {(ability) => (
                  <option value={ability} selected={props.sheet.spellcasting_ability === ability}>
                    {abilityShort(ability)}
                  </option>
                )}
              </For>
            </select>
          </label>
          <span class="actions-box__casting-value">
            {m.sheet_spell_save_dc()} <strong>{props.sheet.spell_save_dc}</strong>
          </span>
          <span class="actions-box__casting-value">
            {m.sheet_spell_attack_bonus()}{" "}
            <strong>{formatSigned(props.sheet.spell_attack_bonus)}</strong>
          </span>
        </div>
      </Show>

      <div class="actions-box__head" aria-hidden="true">
        <span>{m.sheet_actions_name()}</span>
        <span>{m.sheet_actions_attack_column()}</span>
        <span>{m.sheet_actions_damage_column()}</span>
      </div>
      <ul class="actions-box__list">
        <For
          each={listed()}
          keyed={(action: SheetAction) => action.id}
          fallback={
            <li class="actions-box__empty muted">
              {tab() === "attack"
                ? m.sheet_actions_empty_attacks()
                : m.sheet_actions_empty_spells()}
            </li>
          }
        >
          {(action) => (
            <li class="actions-box__row">
              <Show
                when={canEdit()}
                fallback={<span class="actions-box__cell">{action().definition.name}</span>}
              >
                <button
                  type="button"
                  class="actions-box__cell actions-box__name"
                  title={
                    editing()
                      ? m.sheet_actions_edit_one({ name: action().definition.name })
                      : m.sheet_actions_roll({ name: action().definition.name })
                  }
                  aria-expanded={
                    asksForSlot(action()) && !editing()
                      ? picking() === action().id
                        ? "true"
                        : "false"
                      : undefined
                  }
                  onClick={() => activate(action())}
                >
                  {action().definition.name}
                </button>
              </Show>
              <span class="actions-box__cell actions-box__number">{attackText(action())}</span>
              <span class="actions-box__cell actions-box__damage">{damageText(action())}</span>
              <Show when={picking() === action().id && !editing()}>
                <fieldset class="actions-box__slots">
                  <legend class="actions-box__slots-label">{m.sheet_cast_at_level()}</legend>
                  <For
                    each={Array.from(
                      { length: SPELL_LEVEL_MAX - (action().definition.spell_level ?? 1) + 1 },
                      (_, i) => (action().definition.spell_level ?? 1) + i,
                    )}
                  >
                    {(level) => (
                      <button
                        type="button"
                        class="btn btn--small"
                        onClick={() => {
                          setPicking(undefined);
                          void props.store.rollAction(action().id, level);
                        }}
                      >
                        {level}
                      </button>
                    )}
                  </For>
                </fieldset>
              </Show>
            </li>
          )}
        </For>
      </ul>

      <Show when={canEdit()}>
        <div class="actions-box__footer">
          {/* biome-ignore lint/a11y/noStaticElementInteractions: hover opening is a mouse convenience; the button opens the menu from the keyboard */}
          <div
            class="new-doc"
            onMouseEnter={() => setNewOpen(true)}
            onMouseLeave={() => setNewOpen(false)}
            onFocusOut={(event) => {
              if (!event.currentTarget.contains(event.relatedTarget as Node | null))
                setNewOpen(false);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") setNewOpen(false);
            }}
          >
            <button
              type="button"
              class="btn btn--small btn--primary"
              aria-haspopup="menu"
              aria-expanded={newOpen() ? "true" : "false"}
              onClick={() => setNewOpen(!newOpen())}
            >
              + {m.sheet_actions_new()}
            </button>
            <Show when={newOpen()}>
              <div class="new-doc__menu actions-box__menu" role="menu">
                <button
                  type="button"
                  role="menuitem"
                  class="new-doc__item"
                  onClick={() => create("attack")}
                >
                  {m.sheet_actions_new_attack()}
                </button>
                <button
                  type="button"
                  role="menuitem"
                  class="new-doc__item"
                  onClick={() => create("spell")}
                >
                  {m.sheet_actions_new_spell()}
                </button>
              </div>
            </Show>
          </div>
          <Show when={editing()}>
            <span class="actions-box__hint muted">{m.sheet_actions_edit_hint()}</span>
          </Show>
          <button
            type="button"
            class={["btn btn--small", { "btn--primary": editing() }]}
            aria-pressed={editing() ? "true" : "false"}
            onClick={() => {
              setEditing(!editing());
              setPicking(undefined);
            }}
          >
            <EditIcon />
            {editing() ? m.sheet_actions_edit_done() : m.sheet_actions_edit()}
          </button>
        </div>
      </Show>
    </section>
  );
}
