// A class feature shared from a sheet, as a chat card: title, action type, origin, level
// and the description, folded when it's long. The text comes with the message, so it's
// readable even where the reader's compendium hides the entry (docs/CLASS_SHEETS.md §6.2).

import type { SheetFeatureText } from "@leiqvtt/client-sdk";
import { createSignal, For, Show } from "solid-js";
import { EntryBody } from "../compendiumEntry";
import type { EntryLink } from "../compendiumText";
import { m } from "../paraglide/messages.js";
import { entryPage } from "../sheet/EntryWindow";
import { openEntryWindow } from "../sheet/entryWindows";
import { featureActionName, featureOrigin } from "../sheet/featureText";

/** Characters of text above which a description starts folded (about six lines). */
const FOLD_OVER = 320;

function textLength(value: unknown): number {
  if (typeof value === "string") return value.length;
  if (Array.isArray(value)) return value.reduce<number>((sum, item) => sum + textLength(item), 0);
  if (typeof value === "object" && value !== null) return textLength(Object.values(value));
  return 0;
}

export function FeatureCard(props: { shared: SheetFeatureText; gameId: string }) {
  const [open, setOpen] = createSignal(false);
  const feature = () => props.shared.feature;
  const long = () =>
    props.shared.parts.reduce(
      (sum, part) =>
        sum +
        textLength(part.data.entries) +
        textLength((part.included ?? []).map((each) => each.data.entries)),
      0,
    ) > FOLD_OVER;
  const follow = (link: EntryLink) =>
    openEntryWindow({
      key: `${link.kind}:${link.key}`,
      gameId: props.gameId,
      title: link.key.split("|")[0] ?? "",
      load: () => entryPage(props.gameId, link),
    });

  return (
    <div class="action-card feature-card">
      <p class="action-card__title">
        <strong>{feature().name}</strong>
        <Show when={feature().action}>
          {(action) => (
            <>
              {" "}
              <span class={["feature__action", `feature__action--${action()}`]}>
                {featureActionName(action())}
              </span>
            </>
          )}
        </Show>
      </p>
      <p class="feature__origin">
        {featureOrigin(feature())} · {props.shared.sheet_name}
      </p>
      <div class={["feature-card__text", { "feature-card__text--folded": long() && !open() }]}>
        <For each={props.shared.parts}>{(part) => <EntryBody entry={part} onLink={follow} />}</For>
      </div>
      <Show when={long()}>
        <button
          type="button"
          class="link-button"
          aria-expanded={open() ? "true" : "false"}
          onClick={() => setOpen(!open())}
        >
          {open() ? m.chat_feature_less() : m.chat_feature_more()}
        </button>
      </Show>
    </div>
  );
}
