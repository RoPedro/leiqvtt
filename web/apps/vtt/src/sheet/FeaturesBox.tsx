// The features column (docs/CLASS_SHEETS.md §6.2 and §6.10), split into a Class tab and an
// Origin tab (race and background): one container per feature with its name, action type,
// origin and level. Click it to read the description; the icon shows it in the chat. Edit mode hides, adds and relabels features.

import type {
  SheetFeature,
  SheetFeatureActionChoice,
  SheetFeatureRef,
  SheetFeatureStatus,
} from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { ClassIcon, EditIcon, MessageCircleIcon, RaceIcon } from "../layout/icons";
import { m } from "../paraglide/messages.js";
import { CompendiumPicker } from "./CompendiumPicker";
import { type FeatureStore, type FeatureTab, featureTab, showFeatureTab } from "./featureStore";
import { featureActionName, featureErrorText, featureOrigin } from "./featureText";
import { SheetPanes, type SheetTabPair, SheetTabs } from "./SheetTabs";

const ACTION_CHOICES: readonly SheetFeatureActionChoice[] = [
  "auto",
  "none",
  "action",
  "bonus",
  "reaction",
];

const TABS: SheetTabPair<FeatureTab> = [
  { id: "class", label: () => m.sheet_class(), icon: () => <ClassIcon /> },
  { id: "origin", label: () => m.sheet_origin(), icon: () => <RaceIcon /> },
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

/** The tab a feature is in. Feats and those added by hand are with the class's, unless the
 *  background gave them. */
function tabOf(feature: SheetFeature): FeatureTab {
  return feature.given_by === "race" || feature.given_by === "background" ? "origin" : "class";
}

export function FeaturesBox(props: { features: FeatureStore; canEdit: boolean }) {
  const [editing, setEditing] = createSignal(false);
  const list = () => props.features.list();
  const tab = () => featureTab(props.features.documentId);
  const withStatus = (tab: FeatureTab, status: SheetFeatureStatus) =>
    (list()?.features ?? []).filter(
      (feature) => feature.status === status && tabOf(feature) === tab,
    );
  const needsSubclass = (tab: FeatureTab) => {
    const current = list();
    return (
      tab === "class" &&
      current?.class !== undefined &&
      current.subclass === undefined &&
      current.subclass_level !== undefined &&
      current.level >= current.subclass_level
    );
  };
  /** What a tab's "About" buttons describe: the subclass, or the race and then the
   *  background. The subrace's description includes its race's. */
  const abouts = (tab: FeatureTab): { about: SheetFeatureRef; name: string }[] => {
    const current = list();
    const named = (about: SheetFeatureRef | undefined, name: string) =>
      about ? [{ about, name }] : [];
    if (tab === "class") return named(current?.subclass?.about, current?.subclass?.name ?? "");
    const { race, subrace, background } = current ?? {};
    const raceName =
      race && subrace
        ? m.sheet_race_full({ race: race.name, subrace: subrace.name })
        : (race?.name ?? "");
    return [
      ...named(subrace?.about ?? race?.about, raceName),
      ...named(background?.about, background?.name ?? ""),
    ];
  };
  const emptyText = (tab: FeatureTab) => {
    if (tab === "class") return m.sheet_features_none();
    return list()?.race || list()?.background
      ? m.sheet_features_race_empty()
      : m.sheet_features_race_none();
  };
  const setShown = (feature: SheetFeature, shown: boolean) =>
    void props.features.update({ kind: feature.kind, key: feature.key, shown });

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
  const Offered = (p: {
    tab: FeatureTab;
    title: string;
    status: SheetFeatureStatus;
    button: string;
  }) => (
    <Show when={withStatus(p.tab, p.status).length > 0}>
      <h5 class="features-box__group">{p.title}</h5>
      <ul class="features-box__offered">
        <For each={withStatus(p.tab, p.status)} keyed={(f: SheetFeature) => `${f.kind}:${f.key}`}>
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

  const Pane = (p: { tab: FeatureTab }) => (
    <>
      <For each={abouts(p.tab)} keyed={(each) => `${each.about.kind}:${each.about.key}`}>
        {(each) => (
          <button
            type="button"
            class="features-box__about"
            onClick={() => props.features.open(each().about, each().name)}
          >
            {m.sheet_subclass_about({ name: each().name })}
          </button>
        )}
      </For>
      <div class="features-box__scroll">
        <Show when={needsSubclass(p.tab)}>
          <p class="features-box__note">{m.sheet_subclass_choose()}</p>
        </Show>
        <Show when={list() && withStatus(p.tab, "shown").length === 0 && !needsSubclass(p.tab)}>
          <p class="muted features-box__note">{emptyText(p.tab)}</p>
        </Show>
        <ul class="features-box__list">
          <For each={withStatus(p.tab, "shown")} keyed={(f: SheetFeature) => `${f.kind}:${f.key}`}>
            {(feature) => <Feature feature={feature()} />}
          </For>
        </ul>
        <Show when={editing()}>
          <Offered
            tab={p.tab}
            title={m.sheet_features_optional()}
            status="optional"
            button={m.sheet_features_take()}
          />
          <Offered
            tab={p.tab}
            title={m.sheet_features_hidden()}
            status="hidden"
            button={m.sheet_features_show()}
          />
          {/* What a race or background gives only comes with it. */}
          <Show when={p.tab === "class"}>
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
    </>
  );

  return (
    <section class="sheet-panel features-box">
      <h4 class="features-box__title">{m.sheet_features()}</h4>
      <SheetTabs
        tabs={TABS}
        active={tab()}
        onSelect={(id) => showFeatureTab(props.features.documentId, id)}
      />
      <Show when={props.features.error()}>
        {(code) => (
          <p class="form-error" role="alert">
            {featureErrorText(code())}
          </p>
        )}
      </Show>

      <SheetPanes tabs={TABS} active={tab()}>
        {(id) => <Pane tab={id} />}
      </SheetPanes>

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
