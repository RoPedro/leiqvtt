// The features column (docs/CLASS_SHEETS.md §6.2 and §6.10), split into a Class tab and a
// Race tab: one container per feature with its name, action type, origin and level. Click it to read the description; the icon shows
// it in the chat. Edit mode hides, adds and relabels features.

import type {
  SheetFeature,
  SheetFeatureActionChoice,
  SheetFeatureStatus,
} from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { ClassIcon, EditIcon, MessageCircleIcon, RaceIcon } from "../layout/icons";
import { m } from "../paraglide/messages.js";
import { CompendiumPicker } from "./CompendiumPicker";
import { type FeatureStore, type FeatureTab, featureTab, showFeatureTab } from "./featureStore";
import { featureActionName, featureErrorText, featureOrigin } from "./featureText";

const ACTION_CHOICES: readonly SheetFeatureActionChoice[] = [
  "auto",
  "none",
  "action",
  "bonus",
  "reaction",
];

function choiceName(choice: SheetFeatureActionChoice): string {
  switch (choice) {
    case "auto":
      return m.sheet_feature_action_auto();
    case "none":
      return m.sheet_feature_action_none();
    default:
      return featureActionName(choice);
  }
}

export function FeaturesBox(props: { features: FeatureStore; canEdit: boolean }) {
  const [editing, setEditing] = createSignal(false);
  const list = () => props.features.list();
  const tab = () => featureTab(props.features.documentId);
  /** The open tab's features. Feats and those added by hand are with the class's. */
  const withStatus = (status: SheetFeatureStatus) =>
    (list()?.features ?? []).filter(
      (feature) =>
        feature.status === status && (feature.kind === "race_trait") === (tab() === "race"),
    );
  const needsSubclass = () => {
    const current = list();
    return (
      tab() === "class" &&
      current?.class !== undefined &&
      current.subclass === undefined &&
      current.subclass_level !== undefined &&
      current.level >= current.subclass_level
    );
  };
  /** What the open tab's "About" button describes: the subclass, or the race. The subrace's
   *  description includes its race's. */
  const about = () => {
    const current = list();
    if (tab() === "class") {
      const subclass = current?.subclass;
      return subclass?.about && { about: subclass.about, name: subclass.name };
    }
    const about = current?.subrace?.about ?? current?.race?.about;
    if (!current?.race || !about) return undefined;
    const name = current.subrace
      ? m.sheet_race_full({ race: current.race.name, subrace: current.subrace.name })
      : current.race.name;
    return { about, name };
  };
  const emptyText = () => {
    if (tab() === "class") return m.sheet_features_none();
    return list()?.race ? m.sheet_features_race_empty() : m.sheet_features_race_none();
  };
  const setShown = (feature: SheetFeature, shown: boolean) =>
    void props.features.update({ kind: feature.kind, key: feature.key, shown });

  const TabButton = (p: { tab: FeatureTab }) => (
    <button
      type="button"
      role="tab"
      class="actions-box__tab"
      aria-selected={tab() === p.tab ? "true" : "false"}
      onClick={() => showFeatureTab(props.features.documentId, p.tab)}
    >
      {/* The icons sit on the outer sides, as in the actions box. */}
      <Show when={p.tab === "class"} fallback={<span>{m.sheet_race()}</span>}>
        <ClassIcon />
        <span>{m.sheet_class()}</span>
      </Show>
      <Show when={p.tab === "race"}>
        <RaceIcon />
      </Show>
    </button>
  );

  const Feature = (p: { feature: SheetFeature }) => (
    <li class="feature">
      <button
        type="button"
        class="feature__open"
        title={m.sheet_features_open({ name: p.feature.name })}
        onClick={() => props.features.open(p.feature, p.feature.name)}
      >
        <span class="feature__title">
          <span class="feature__name">{p.feature.name}</span>
          <Show when={p.feature.action}>
            {(action) => (
              <span class={["feature__action", `feature__action--${action()}`]}>
                {featureActionName(action())}
              </span>
            )}
          </Show>
        </span>
        <span class="feature__origin">{featureOrigin(p.feature)}</span>
      </button>
      <Show when={props.canEdit}>
        <button
          type="button"
          class="icon-button feature__share"
          aria-label={m.sheet_features_share({ name: p.feature.name })}
          title={m.sheet_features_share({ name: p.feature.name })}
          onClick={() => void props.features.share(p.feature)}
        >
          <MessageCircleIcon />
        </button>
      </Show>
      <Show when={editing()}>
        <div class="feature__edit">
          <select
            class="settings__select feature__action-choice"
            aria-label={m.sheet_feature_action_label({ name: p.feature.name })}
            onChange={(event) =>
              void props.features.update({
                kind: p.feature.kind,
                key: p.feature.key,
                action: event.currentTarget.value as SheetFeatureActionChoice,
              })
            }
          >
            <For each={ACTION_CHOICES}>
              {(choice) => (
                <option value={choice} selected={choice === (p.feature.action ?? "none")}>
                  {choiceName(choice)}
                </option>
              )}
            </For>
          </select>
          <button type="button" class="btn btn--small" onClick={() => setShown(p.feature, false)}>
            {p.feature.added ? m.sheet_features_remove() : m.sheet_features_hide()}
          </button>
        </div>
      </Show>
    </li>
  );

  /** Features off the sheet that can be put on it. */
  const Offered = (p: { title: string; status: SheetFeatureStatus; button: string }) => (
    <Show when={withStatus(p.status).length > 0}>
      <h5 class="features-box__group">{p.title}</h5>
      <ul class="features-box__offered">
        <For each={withStatus(p.status)} keyed={(f: SheetFeature) => `${f.kind}:${f.key}`}>
          {(feature) => (
            <li class="feature__edit">
              <button
                type="button"
                class="sheet-roll feature__name"
                title={m.sheet_features_open({ name: feature().name })}
                onClick={() => props.features.open(feature(), feature().name)}
              >
                {feature().name}
              </button>
              <button
                type="button"
                class="btn btn--small"
                onClick={() => setShown(feature(), true)}
              >
                {p.button}
              </button>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );

  return (
    <section class="sheet-panel features-box">
      <h4 class="features-box__title">{m.sheet_features()}</h4>
      <div class="actions-box__tabs" role="tablist">
        <TabButton tab="class" />
        <span class="actions-box__divider" aria-hidden="true">
          |
        </span>
        <TabButton tab="race" />
      </div>
      <Show when={about()}>
        {(current) => (
          <button
            type="button"
            class="features-box__about"
            onClick={() => props.features.open(current().about, current().name)}
          >
            {m.sheet_subclass_about({ name: current().name })}
          </button>
        )}
      </Show>
      <Show when={props.features.error()}>
        {(code) => (
          <p class="form-error" role="alert">
            {featureErrorText(code())}
          </p>
        )}
      </Show>

      <div class="features-box__scroll">
        <Show when={needsSubclass()}>
          <p class="features-box__note">{m.sheet_subclass_choose()}</p>
        </Show>
        <Show when={list() && withStatus("shown").length === 0 && !needsSubclass()}>
          <p class="muted features-box__note">{emptyText()}</p>
        </Show>
        <ul class="features-box__list">
          <For each={withStatus("shown")} keyed={(f: SheetFeature) => `${f.kind}:${f.key}`}>
            {(feature) => <Feature feature={feature()} />}
          </For>
        </ul>
        <Show when={editing()}>
          <Offered
            title={m.sheet_features_optional()}
            status="optional"
            button={m.sheet_features_take()}
          />
          <Offered
            title={m.sheet_features_hidden()}
            status="hidden"
            button={m.sheet_features_show()}
          />
          {/* A race's traits only come with the race. */}
          <Show when={tab() === "class"}>
            <CompendiumPicker
              gameId={props.features.gameId}
              kinds={["feat", "class_feature", "subclass_feature", "optional_feature"]}
              label={m.sheet_features_add()}
              placeholder={m.sheet_features_add_placeholder()}
              onPick={(entry) =>
                void props.features.update({ kind: entry.kind, key: entry.key, shown: true })
              }
            />
          </Show>
        </Show>
      </div>

      <Show when={props.canEdit}>
        <div class="features-box__footer">
          <button
            type="button"
            class={["btn btn--small", { "btn--primary": editing() }]}
            aria-pressed={editing() ? "true" : "false"}
            onClick={() => setEditing(!editing())}
          >
            <EditIcon />
            {editing() ? m.sheet_actions_edit_done() : m.sheet_actions_edit()}
          </button>
        </div>
      </Show>
    </section>
  );
}
