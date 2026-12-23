// Armor, weapons, tools and languages, under the skills as on the official sheet
// (docs/CLASS_SHEETS.md §6.9), and what the race lets the player pick. The server says
// what each race and class gives.

import type {
  SheetFeatures,
  SheetGrant,
  SheetGrantChoice,
  SheetGrantKind,
} from "@leiqvtt/client-sdk";
import { For, Repeat, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import type { FeatureStore } from "./featureStore";
import { choiceKindName, grantKindName, grantName } from "./grantText";

const KINDS: readonly SheetGrantKind[] = ["armor", "weapon", "tool", "language"];

const same = (a: SheetGrant, b: SheetGrant) => a.kind === b.kind && a.value === b.value;
const id = (grant: SheetGrant) => `${grant.kind}:${grant.value}`;

/** How many of the race's picks the player still has to make. */
export function missingPicks(list: SheetFeatures | undefined): number {
  return (list?.race_choices ?? []).reduce(
    (sum, choice) => sum + choice.count - choice.picked.length,
    0,
  );
}

export function ProficienciesBox(props: {
  features: FeatureStore;
  canEdit: boolean;
  ref?: (element: HTMLElement) => void;
}) {
  const list = () => props.features.list();
  const choices = () => list()?.race_choices ?? [];
  const ofKind = (kind: SheetGrantKind) =>
    (list()?.proficiencies ?? []).filter((each) => each.kind === kind);

  /** Replaces one pick (none to clear it) and sends all of them. */
  const pick = (choice: number, place: number, value: string) => {
    const picks = choices().flatMap((each, index) => {
      if (index !== choice) return each.picked;
      const picked = [...each.picked];
      const option = each.options.find((o) => id(o) === value);
      picked.splice(place, 1, ...(option ? [option] : []));
      return picked;
    });
    void props.features.setRace(list()?.race?.key, list()?.subrace?.key, picks);
  };

  const Pick = (p: { choice: SheetGrantChoice; index: number; place: number }) => {
    const current = () => p.choice.picked[p.place];
    /** Without what the other fields of this choice already have. */
    const options = () =>
      p.choice.options.filter(
        (option) =>
          !p.choice.picked.some((taken, place) => place !== p.place && same(taken, option)),
      );
    return (
      <label class="proficiencies-box__pick">
        <span>
          {m.sheet_race_choice({
            kind: choiceKindName(p.choice),
            number: p.place + 1,
            count: p.choice.count,
          })}
        </span>
        <select
          class="settings__select"
          onChange={(event) => pick(p.index, p.place, event.currentTarget.value)}
        >
          <option value="" selected={current() === undefined}>
            {m.sheet_race_choice_unset()}
          </option>
          <For each={options()} keyed={id}>
            {(option) => (
              <option
                value={id(option())}
                selected={current() !== undefined && same(option(), current() as SheetGrant)}
              >
                {grantName(option())}
              </option>
            )}
          </For>
        </select>
      </label>
    );
  };

  return (
    <section class="sheet-panel proficiencies-box" ref={props.ref}>
      <h4 class="proficiencies-box__title">{m.sheet_proficiencies()}</h4>
      <Show when={(list()?.proficiencies ?? []).length === 0 && choices().length === 0}>
        <p class="muted proficiencies-box__none">{m.sheet_proficiencies_none()}</p>
      </Show>
      <dl class="proficiencies-box__list">
        <For each={KINDS}>
          {(kind) => (
            <Show when={ofKind(kind).length > 0}>
              <dt>{grantKindName(kind)}</dt>
              <dd>
                <ul class="proficiencies-box__values">
                  <For each={ofKind(kind)} keyed={id}>
                    {(line) => (
                      <li title={m.sheet_proficiencies_origin({ origin: line().origin })}>
                        {grantName(line())}
                      </li>
                    )}
                  </For>
                </ul>
              </dd>
            </Show>
          )}
        </For>
      </dl>
      <Show when={props.canEdit && choices().length > 0}>
        <fieldset class="proficiencies-box__picks">
          <legend>{m.sheet_race_choices()}</legend>
          {/* By place, not by content: a pick must not rebuild the field in use. */}
          <For each={choices()} keyed={false}>
            {(choice, index) => (
              <Repeat count={choice().count}>
                {(place) => <Pick choice={choice()} index={index} place={place} />}
              </Repeat>
            )}
          </For>
        </fieldset>
      </Show>
    </section>
  );
}
