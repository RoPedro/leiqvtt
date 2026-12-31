// Hit points and temporary hit points, in the combat container. The server reads what is
// typed (a value, or a macro such as "20+5"), so nothing is computed here.

import type { SheetHitPoints, SheetHitPointsEntry } from "@leiqvtt/client-sdk";
import { createEffect, createSignal, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import type { SheetStore } from "./sheetStore";
import "./hitPoints.css";

/**
 * A box that saves only on Enter. Leaving it puts the value back; a refused entry stays,
 * to be corrected.
 */
function EntryField(props: {
  value: number;
  label: string;
  title: string;
  canEdit: boolean;
  save: (entry: SheetHitPointsEntry) => Promise<boolean>;
}) {
  let field: HTMLInputElement | undefined;
  /** The value last written to the field: macros are typed around it. */
  let shown = 0;
  let typing = false;
  let saving = false;
  const [refused, setRefused] = createSignal(false);

  const show = (value: number) => {
    shown = value;
    typing = false;
    setRefused(false);
    if (field) field.value = String(value);
  };

  // Not `value={…}`: a change from someone else must not erase what is being typed.
  createEffect(
    () => props.value,
    (value) => {
      if (!typing) show(value);
    },
  );

  const submit = async () => {
    if (!field || saving) return;
    saving = true;
    const saved = await props.save({ text: field.value, shown });
    saving = false;
    if (saved) show(props.value);
    else setRefused(typing);
  };

  return (
    <input
      ref={(element) => {
        field = element;
      }}
      class="hit-points__field"
      type="text"
      autocomplete="off"
      maxlength="16"
      disabled={!props.canEdit}
      aria-label={props.label}
      aria-invalid={refused() ? "true" : undefined}
      title={props.canEdit ? props.title : undefined}
      onInput={() => {
        typing = true;
        setRefused(false);
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        void submit();
      }}
      onBlur={() => show(props.value)}
    />
  );
}

export function HitPointsBox(props: {
  store: SheetStore;
  hitPoints: SheetHitPoints;
  canEdit: boolean;
}) {
  const maximum = () => m.sheet_hit_points_max({ value: props.hitPoints.max ?? "—" });
  const adjust = (change: number) =>
    void props.store.update({ hit_points: { type: "adjust", data: change } });

  const StepButton = (p: { change: number; sign: string; label: string }) => (
    <Show when={props.canEdit}>
      <button
        type="button"
        class="hit-points__step"
        aria-label={p.label}
        title={p.label}
        onClick={() => adjust(p.change)}
      >
        {p.sign}
      </button>
    </Show>
  );

  return (
    <fieldset class="combat-stat hit-points" aria-label={m.sheet_hit_points()}>
      <legend class="hit-points__legend">
        <Show
          when={props.canEdit && props.hitPoints.max !== undefined}
          fallback={<span class="hit-points__max">{maximum()}</span>}
        >
          <button
            type="button"
            class="hit-points__max hit-points__max--reset"
            title={m.sheet_hit_points_reset()}
            onClick={() => void props.store.update({ hit_points: { type: "reset" } })}
          >
            {maximum()}
          </button>
        </Show>
      </legend>
      <div class="hit-points__row">
        <StepButton change={-1} sign="−" label={m.sheet_hit_points_decrease()} />
        <EntryField
          value={props.hitPoints.current}
          label={m.sheet_hit_points()}
          title={m.sheet_hit_points_hint()}
          canEdit={props.canEdit}
          save={(entry) => props.store.update({ hit_points: { type: "enter", data: entry } })}
        />
        <StepButton change={1} sign="+" label={m.sheet_hit_points_increase()} />
      </div>
      <span class="combat-stat__label">{m.sheet_hit_points()}</span>
    </fieldset>
  );
}

export function TemporaryHitPointsBox(props: {
  store: SheetStore;
  hitPoints: SheetHitPoints;
  canEdit: boolean;
}) {
  return (
    <div class="combat-stat hit-points--temporary">
      <EntryField
        value={props.hitPoints.temporary}
        label={m.sheet_temp_hit_points()}
        title={m.sheet_temp_hit_points_hint()}
        canEdit={props.canEdit}
        save={(entry) => props.store.update({ temporary_hit_points: entry })}
      />
      <span class="combat-stat__label">{m.sheet_temp_hit_points()}</span>
    </div>
  );
}
