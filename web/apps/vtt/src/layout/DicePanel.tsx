import {
  ApiRequestError,
  type RollRequest,
  type RollResult,
  type RollVisibility,
} from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { api } from "../api";
import { m } from "../paraglide/messages.js";
import { getLocale } from "../paraglide/runtime.js";
import { ariaBool } from "./aria";
import { clamp, loadChoice, loadNumber, save } from "./persist";
import { createSlidingIndicator } from "./slidingIndicator";

/** The 5e dice. */
const DICE = [4, 6, 8, 10, 12, 20, 100] as const;
const VISIBILITIES: readonly RollVisibility[] = ["public", "gm", "self"];
// Same limits as crates/protocol/src/roll.rs (ROLL_COUNT_MAX, ROLL_MODIFIER_MAX); the
// server checks them again.
const COUNT_MAX = 100;
const MODIFIER_MAX = 100;

function formatSigned(value: number): string {
  return new Intl.NumberFormat(getLocale(), { signDisplay: "exceptZero" }).format(value);
}

/** "3d6", or "3d6 +2 each" (the modifier is added to every die). */
function formula(count: number, sides: number, modifier: number): string {
  const dice = `${count}d${sides}`;
  return modifier === 0 ? dice : m.dice_formula_each({ dice, modifier: formatSigned(modifier) });
}

function visibilityLabel(visibility: RollVisibility): string {
  switch (visibility) {
    case "gm":
      return m.dice_visibility_gm();
    case "self":
      return m.dice_visibility_self();
    default:
      return m.dice_visibility_public();
  }
}

function visibilityHint(visibility: RollVisibility): string {
  switch (visibility) {
    case "gm":
      return m.dice_visibility_gm_hint();
    case "self":
      return m.dice_visibility_self_hint();
    default:
      return m.dice_visibility_public_hint();
  }
}

function errorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "roll_count_invalid":
      return m.dice_error_count({ max: COUNT_MAX });
    case "roll_modifier_invalid":
      return m.dice_error_modifier({ max: MODIFIER_MAX });
    case "campaign_not_found":
      return m.game_not_found_title();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

/**
 * Dice roller, opened from the tools bar. Top to bottom: quick rolls (one die, no
 * modifier), a custom roll (how many dice, which die, a modifier added to each die), who
 * sees the roll, and the result. The server rolls (`POST /campaigns/{id}/rolls`, or
 * `POST /rolls` outside a game, as in the layout mockup).
 */
export function DicePanel(props: {
  id: string;
  open: boolean;
  gameId?: string | undefined;
  onClose: () => void;
}) {
  const [count, setCount] = createSignal(loadNumber("dice.count", 1, 1, COUNT_MAX));
  const [sides, setSides] = createSignal<number>(
    Number(loadChoice("dice.sides", DICE.map(String), "20")),
  );
  const [modifier, setModifier] = createSignal(
    loadNumber("dice.modifier", 0, -MODIFIER_MAX, MODIFIER_MAX),
  );
  const [visibility, setVisibility] = createSignal<RollVisibility>(
    loadChoice("dice.visibility", VISIBILITIES, "public"),
  );
  const slider = createSlidingIndicator(visibility, visibility());
  const [result, setResult] = createSignal<RollResult | undefined>();
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);

  const changeCount = (value: number) => {
    const next = clamp(Math.trunc(value) || 1, 1, COUNT_MAX);
    setCount(next);
    save("dice.count", next);
  };
  const changeModifier = (value: number) => {
    const next = clamp(Math.trunc(value) || 0, -MODIFIER_MAX, MODIFIER_MAX);
    setModifier(next);
    save("dice.modifier", next);
  };
  const changeSides = (value: number) => {
    setSides(value);
    save("dice.sides", value);
  };
  const changeVisibility = (value: RollVisibility) => {
    setVisibility(value);
    save("dice.visibility", value);
  };

  const disabled = () => busy();

  const roll = async (request: RollRequest) => {
    if (busy()) return;
    setBusy(true);
    setError(undefined);
    try {
      setResult(await api.roll(props.gameId, request));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const rollQuick = (die: number) =>
    roll({ count: 1, sides: die, modifier: 0, visibility: visibility() });
  const rollCustom = () =>
    roll({ count: count(), sides: sides(), modifier: modifier(), visibility: visibility() });

  return (
    <section
      id={props.id}
      class={["dice-panel", { "dice-panel--open": props.open }]}
      aria-label={m.dice_panel_label()}
      aria-hidden={ariaBool(!props.open)}
      inert={!props.open}
      onKeyDown={(event) => {
        if (event.key === "Escape") props.onClose();
      }}
    >
      {/* 1. Quick rolls: one die, no modifier. */}
      <div class="dice-panel__section">
        <h3 class="dice-panel__title">
          {m.dice_quick_title()} <span class="dice-panel__subtitle">· {m.dice_quick_hint()}</span>
        </h3>
        <div class="dice-panel__quick">
          <For each={DICE}>
            {(die) => (
              <button
                type="button"
                class="dice-chip"
                title={m.dice_quick_roll({ die: `d${die}` })}
                aria-label={m.dice_quick_roll({ die: `d${die}` })}
                disabled={disabled()}
                onClick={() => rollQuick(die)}
              >
                d{die}
              </button>
            )}
          </For>
        </div>
      </div>

      {/* 2. Custom roll: how many dice, which die, modifier per die. */}
      <div class="dice-panel__section dice-panel__section--custom">
        <h3 class="dice-panel__title">{m.dice_custom_title()}</h3>
        <div class="dice-panel__custom">
          <Stepper
            label={m.dice_count_label()}
            less={m.dice_count_less()}
            more={m.dice_count_more()}
            value={count()}
            display={String(count())}
            min={1}
            max={COUNT_MAX}
            onChange={changeCount}
          />
          <label class="dice-field">
            <span class="dice-field__label">{m.dice_type_label()}</span>
            <select
              class="dice-select"
              value={String(sides())}
              onChange={(event) => changeSides(Number(event.currentTarget.value))}
            >
              <For each={DICE}>{(die) => <option value={String(die)}>d{die}</option>}</For>
            </select>
          </label>
          <Stepper
            label={m.dice_modifier_label()}
            less={m.dice_modifier_less()}
            more={m.dice_modifier_more()}
            value={modifier()}
            display={formatSigned(modifier())}
            min={-MODIFIER_MAX}
            max={MODIFIER_MAX}
            onChange={changeModifier}
          />
        </div>
        <button
          type="button"
          class="btn btn--primary dice-panel__roll"
          disabled={disabled()}
          onClick={rollCustom}
        >
          {m.dice_roll_button({ formula: formula(count(), sides(), modifier()) })}
        </button>
      </div>

      {/* 3. Who sees the roll. */}
      <div class="dice-panel__section">
        <fieldset class="dice-visibility">
          <div class="dice-visibility__options" ref={slider.containerRef}>
            <span class="dice-visibility__indicator" aria-hidden="true" ref={slider.indicatorRef} />
            <For each={VISIBILITIES}>
              {(option) => (
                <label
                  class="dice-visibility__option"
                  title={visibilityHint(option)}
                  ref={slider.itemRef(option)}
                >
                  <input
                    class="dice-visibility__input"
                    type="radio"
                    name={`${props.id}-visibility`}
                    value={option}
                    checked={visibility() === option}
                    onChange={() => changeVisibility(option)}
                  />
                  {visibilityLabel(option)}
                </label>
              )}
            </For>
          </div>
        </fieldset>
        <p class="dice-panel__hint">{visibilityHint(visibility())}</p>
      </div>

      {/* 4. Result: each die + modifier, then the total. */}
      <div class="dice-result" aria-live="polite">
        <h3 class="dice-panel__title">{m.dice_results_title()}</h3>
        <Show when={error()}>
          <p class="dice-result__error" role="alert">
            {error()}
          </p>
        </Show>
        <Show when={result()} fallback={<p class="dice-panel__hint">{m.dice_results_empty()}</p>}>
          {(r) => (
            <>
              <p class="dice-result__formula">
                {formula(r().count, r().sides, r().modifier)} · {visibilityLabel(r().visibility)}
              </p>
              <div class="dice-result__line">
                <For each={r().dice}>
                  {(die, index) => (
                    <>
                      <Show when={index() > 0}>
                        <span class="dice-result__op" aria-hidden="true">
                          +
                        </span>
                      </Show>
                      <span
                        class={[
                          "dice-result__die",
                          {
                            "dice-result__die--max": die === r().sides,
                            "dice-result__die--min": die === 1,
                          },
                        ]}
                      >
                        {die}
                        <Show when={r().modifier !== 0}>
                          <span class="dice-result__mod">
                            {" "}
                            {r().modifier > 0 ? "+" : "−"} {Math.abs(r().modifier)}
                          </span>
                        </Show>
                      </span>
                    </>
                  )}
                </For>
                <span class="dice-result__op" aria-hidden="true">
                  =
                </span>
                <span class="visually-hidden">{m.dice_results_total({ total: r().total })}</span>
                <span class="dice-result__total" aria-hidden="true">
                  {r().total}
                </span>
              </div>
            </>
          )}
        </Show>
      </div>

      <p class="dice-panel__note dice-panel__note--muted">{m.dice_not_shared_note()}</p>
    </section>
  );
}

/** − value + control; the value can also be typed. */
function Stepper(props: {
  label: string;
  less: string;
  more: string;
  value: number;
  display: string;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  return (
    <div class="dice-field">
      <span class="dice-field__label">{props.label}</span>
      <div class="stepper">
        <button
          type="button"
          class="stepper__button"
          aria-label={props.less}
          title={props.less}
          disabled={props.value <= props.min}
          onClick={() => props.onChange(props.value - 1)}
        >
          −
        </button>
        <input
          class="stepper__value"
          type="text"
          inputmode="numeric"
          aria-label={props.label}
          value={props.display}
          onChange={(event) => {
            const typed = Number(event.currentTarget.value.replace("−", "-").replace("+", ""));
            props.onChange(Number.isFinite(typed) ? typed : props.value);
            // Show the clamped, formatted value even if it didn't change.
            event.currentTarget.value = props.display;
          }}
        />
        <button
          type="button"
          class="stepper__button"
          aria-label={props.more}
          title={props.more}
          disabled={props.value >= props.max}
          onClick={() => props.onChange(props.value + 1)}
        >
          +
        </button>
      </div>
    </div>
  );
}
