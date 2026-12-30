// The top of the sheet's middle column, reserved for combat numbers (docs/CLASS_SHEETS.md
// §6.5): nothing else goes in here. Boxes that aren't built yet are dimmed labels, so
// their place is kept and nobody takes them for something that works.

import type { Sheet } from "@leiqvtt/client-sdk";
import { Show } from "solid-js";
import { formatSigned } from "../layout/RollBreakdown";
import { m } from "../paraglide/messages.js";
import { DeathSavesBox } from "./DeathSavesBox";
import { HitPointsBox, TemporaryHitPointsBox } from "./HitPointsBox";
import type { SheetStore } from "./sheetStore";

function CombatStat(props: {
  label: string;
  value?: string | undefined;
  area: string;
  /** Why there is no value, when it isn't that the box isn't built. */
  emptyTitle?: string;
}) {
  return (
    <div
      class={["combat-stat", { "combat-stat--empty": props.value === undefined }]}
      style={{ "grid-area": props.area }}
      title={props.value === undefined ? (props.emptyTitle ?? m.sheet_not_built()) : undefined}
    >
      <Show when={props.value}>{(value) => <span class="combat-stat__value">{value()}</span>}</Show>
      <span class="combat-stat__label">{props.label}</span>
    </div>
  );
}

/** An NPC's, for players: the server doesn't send them. */
function HiddenHitPoints() {
  return (
    <>
      <CombatStat area="hp" label={m.sheet_hit_points()} emptyTitle={m.sheet_hit_points_hidden()} />
      <CombatStat
        area="temp"
        label={m.sheet_temp_hit_points()}
        emptyTitle={m.sheet_hit_points_hidden()}
      />
    </>
  );
}

export function CombatBox(props: { store: SheetStore; sheet: Sheet; hitDie: number | undefined }) {
  return (
    <section class="combat-box" aria-label={m.sheet_combat()}>
      <CombatStat area="ac" label={m.sheet_armor_class()} />
      <CombatStat
        area="initiative"
        label={m.sheet_initiative()}
        value={formatSigned(props.sheet.initiative)}
      />
      <CombatStat area="speed" label={m.sheet_speed()} />
      <Show when={props.sheet.hit_points} fallback={<HiddenHitPoints />}>
        {(hitPoints) => (
          <>
            <HitPointsBox
              store={props.store}
              hitPoints={hitPoints()}
              canEdit={props.sheet.can_edit}
            />
            <TemporaryHitPointsBox
              store={props.store}
              hitPoints={hitPoints()}
              canEdit={props.sheet.can_edit}
            />
          </>
        )}
      </Show>
      <CombatStat
        area="dice"
        label={m.sheet_hit_dice()}
        value={props.hitDie === undefined ? undefined : `${props.sheet.level}d${props.hitDie}`}
      />
      <Show
        when={props.sheet.death_saves}
        fallback={
          <CombatStat
            area="death"
            label={m.sheet_death_saves()}
            emptyTitle={m.sheet_death_saves_hidden()}
          />
        }
      >
        {(saves) => (
          <DeathSavesBox store={props.store} saves={saves()} canEdit={props.sheet.can_edit} />
        )}
      </Show>
    </section>
  );
}
