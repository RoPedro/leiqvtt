// The top of the sheet's middle column, reserved for combat numbers (docs/CLASS_SHEETS.md
// §6.5): nothing else goes in here. Boxes that aren't built yet are dimmed labels, so
// their place is kept and nobody takes them for something that works.

import { Show } from "solid-js";
import { formatSigned } from "../layout/RollBreakdown";
import { m } from "../paraglide/messages.js";

function CombatStat(props: { label: string; value?: string | undefined; area: string }) {
  return (
    <div
      class={["combat-stat", { "combat-stat--empty": props.value === undefined }]}
      style={{ "grid-area": props.area }}
      title={props.value === undefined ? m.sheet_not_built() : undefined}
    >
      <Show when={props.value}>{(value) => <span class="combat-stat__value">{value()}</span>}</Show>
      <span class="combat-stat__label">{props.label}</span>
    </div>
  );
}

export function CombatBox(props: {
  initiative: number;
  level: number;
  hitDie: number | undefined;
}) {
  return (
    <section class="combat-box" aria-label={m.sheet_combat()}>
      <CombatStat area="ac" label={m.sheet_armor_class()} />
      <CombatStat
        area="initiative"
        label={m.sheet_initiative()}
        value={formatSigned(props.initiative)}
      />
      <CombatStat area="speed" label={m.sheet_speed()} />
      <CombatStat area="hp" label={m.sheet_hit_points()} />
      <CombatStat area="temp" label={m.sheet_temp_hit_points()} />
      <CombatStat
        area="dice"
        label={m.sheet_hit_dice()}
        value={props.hitDie === undefined ? undefined : `${props.level}d${props.hitDie}`}
      />
      <CombatStat area="death" label={m.sheet_death_saves()} />
    </section>
  );
}
