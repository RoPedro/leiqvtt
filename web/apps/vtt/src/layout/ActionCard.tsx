// An attack or spell rolled from a sheet, as a chat card: the attack roll (critical or
// natural 1 marked), the damage by type, the save targets make, and, when the damage
// wasn't rolled with the attack, a "Roll damage" button for whoever rolled it.

import { ApiRequestError, type SheetActionCard, type SheetDamageRoll } from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { rollActionDamage } from "../sheet/sheetStore";
import { abilityShort, damageTypeName } from "../sheet/sheetText";
import { formatSigned } from "./RollBreakdown";

function damageErrorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "forbidden":
      return m.sheet_error_forbidden();
    case "sheet_action_not_found":
    case "sheet_roll_not_found":
      return m.action_editor_error_gone();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

function DamageLine(props: { roll: SheetDamageRoll }) {
  const values = () => props.roll.dice.flatMap((term) => term.values);
  return (
    <p class="action-card__line">
      <span class="action-card__total">{props.roll.total}</span>
      <Show when={props.roll.damage_type}>
        {(type) => <span class="action-card__type">{damageTypeName(type())}</span>}
      </Show>
      <span class="action-card__detail muted">
        {props.roll.formula}
        <Show when={values().length > 0}> ({values().join(", ")})</Show>
      </span>
    </p>
  );
}

export function ActionCard(props: {
  card: SheetActionCard;
  gameId: string;
  entryId: string;
  /** Whether this viewer rolled it (only they and the GM may roll its damage). */
  mayRollDamage: boolean;
}) {
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();
  const [rolled, setRolled] = createSignal(false);
  const card = () => props.card;

  const rollDamage = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await rollActionDamage(props.gameId, card().document_id, card().action_id, props.entryId);
      setRolled(true);
    } catch (e) {
      setError(damageErrorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      class={[
        "action-card",
        {
          "action-card--critical": card().attack?.critical === true || card().critical,
          "action-card--fumble": card().attack?.fumble === true,
        },
      ]}
    >
      <p class="action-card__title">
        <strong>{card().action_name}</strong>
        <span class="muted"> · {card().sheet_name}</span>
        <Show when={card().slot_level}>
          {(level) => <span class="muted"> · {m.chat_action_slot({ level: level() })}</span>}
        </Show>
      </p>

      <Show when={card().attack}>
        {(attack) => (
          <p class="action-card__line">
            <span class="action-card__label">{m.chat_action_attack()}</span>
            <span class="action-card__total">{attack().total}</span>
            <span class="action-card__detail muted">
              d20 {attack().natural} {formatSigned(attack().bonus)}
            </span>
            <Show when={attack().critical}>
              <span class="action-card__badge action-card__badge--critical">
                {m.chat_action_critical()}
              </span>
            </Show>
            <Show when={attack().fumble}>
              <span class="action-card__badge">{m.chat_action_fumble()}</span>
            </Show>
          </p>
        )}
      </Show>

      <Show when={card().damage.length > 0}>
        <div class="action-card__damage">
          <span class="action-card__label">
            {card().critical ? m.chat_action_critical_damage() : m.chat_action_damage()}
          </span>
          <For each={card().damage}>{(roll) => <DamageLine roll={roll} />}</For>
        </div>
      </Show>

      <Show when={card().save}>
        {(save) => (
          <p class="action-card__line">
            <span class="action-card__label">
              {m.chat_action_save({ ability: abilityShort(save().ability), dc: save().dc })}
            </span>
            <Show when={save().half_on_success}>
              <span class="muted">{m.chat_action_half()}</span>
            </Show>
            <Show when={save().effect}>
              <span class="muted">{save().effect}</span>
            </Show>
          </p>
        )}
      </Show>

      <Show when={card().damage_pending && props.mayRollDamage && !rolled()}>
        <button
          type="button"
          class={["btn btn--small", { "btn--primary": card().attack?.critical === true }]}
          disabled={busy()}
          onClick={() => void rollDamage()}
        >
          {card().attack?.critical === true
            ? m.chat_action_roll_crit_damage()
            : m.chat_action_roll_damage()}
        </button>
      </Show>
      <Show when={error()}>
        <p class="form-error" role="alert">
          {error()}
        </p>
      </Show>
    </div>
  );
}
