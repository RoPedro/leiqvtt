// Armor, weapons, tools and languages, under the skills as on the official sheet
// (docs/CLASS_SHEETS.md §6.9), and what the race and the background let the player
// pick. The server says what each of them gives.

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

/** How many of the race's and background's picks the player still has to make. */
export function missingPicks(list: SheetFeatures | undefined): number {
  return [...(list?.race_choices ?? []), ...(list?.background_choices ?? [])].reduce(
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
  const raceChoices = () => list()?.race_choices ?? [];
  const backgroundChoices = () => list()?.background_choices ?? [];
  const ofKind = (kind: SheetGrantKind) =>
    (list()?.proficiencies ?? []).filter((each) => each.kind === kind);

  /** All the picks of `choices` with one replaced (none to clear it). */
  const withPick = (choices: SheetGrantChoice[], choice: number, place: number, value: string) =>
    choices.flatMap((each, index) => {
      if (index !== choice) return each.picked;
      const picked = [...each.picked];
      const option = each.options.find((o) => id(o) === value);
      picked.splice(place, 1, ...(option ? [option] : []));
      return picked;
    });

  const Pick = (p: {
    choice: SheetGrantChoice;
    place: number;
    onPick: (value: string) => void;
  }) => {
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
        <select class="settings__select" onChange={(event) => p.onPick(event.currentTarget.value)}>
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

  /** The choices of the race or the background, sent together after each pick. */
  const Picks = (p: {
    legend: string;
    choices: SheetGrantChoice[];
    onPick: (picks: SheetGrant[]) => void;
  }) => (
    <Show when={props.canEdit && p.choices.length > 0}>
      <fieldset class="proficiencies-box__picks">
        <legend>{p.legend}</legend>
        {/* By place, not by content: a pick must not rebuild the field in use. */}
        <For each={p.choices} keyed={false}>
          {(choice, index) => (
            <Repeat count={choice().count}>
              {(place) => (
                <Pick
                  choice={choice()}
                  place={place}
                  onPick={(value) => p.onPick(withPick(p.choices, index, place, value))}
                />
              )}
            </Repeat>
          )}
        </For>
      </fieldset>
    </Show>
  );

  return (
    <section class="sheet-panel proficiencies-box" ref={props.ref}>
      <h4 class="proficiencies-box__title">{m.sheet_proficiencies()}</h4>
      <Show
        when={
          (list()?.proficiencies ?? []).length === 0 &&
          raceChoices().length === 0 &&
          backgroundChoices().length === 0
        }
      >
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
      <Picks
        legend={m.sheet_race_choices()}
        choices={raceChoices()}
        onPick={(picks) =>
          void props.features.setRace(list()?.race?.key, list()?.subrace?.key, picks)
        }
      />
      <Picks
        legend={m.sheet_background_choices()}
        choices={backgroundChoices()}
        onPick={(picks) => void props.features.setBackground(list()?.background?.key, picks)}
      />
    </section>
  );
}
