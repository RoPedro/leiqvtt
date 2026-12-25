// Two tabs that split a sheet box (Attacks | Spells, Class | Origin) and their panes. The
// underline slides between the tabs, and the panes sit side by side in a strip that slides
// under the box's edge, so one pushes the other out. styles.css times both with
// --transition-panel, which is 0 when animations are off.
//
// Both panes stay mounted, so each keeps its scroll position; the closed one is `inert`.

import type { JSX } from "@solidjs/web";
import { createSlidingIndicator } from "../layout/slidingIndicator";

export interface SheetTab<K extends string> {
  id: K;
  label: () => string;
  icon: () => JSX.Element;
}

export type SheetTabPair<K extends string> = readonly [SheetTab<K>, SheetTab<K>];

export function SheetTabs<K extends string>(props: {
  tabs: SheetTabPair<K>;
  active: K;
  onSelect: (id: K) => void;
}) {
  const [first, second] = props.tabs;
  const underline = createSlidingIndicator(() => props.active, props.active);

  const Tab = (p: { tab: SheetTab<K>; children: JSX.Element }) => (
    <button
      type="button"
      role="tab"
      class="sheet-tabs__tab"
      aria-selected={props.active === p.tab.id ? "true" : "false"}
      ref={underline.itemRef(p.tab.id)}
      onClick={() => props.onSelect(p.tab.id)}
    >
      {p.children}
    </button>
  );

  // The icons sit on the outer sides: <sword> Attacks | Spells <staff>.
  return (
    <div class="sheet-tabs" role="tablist" ref={underline.containerRef}>
      <Tab tab={first}>
        {first.icon()}
        <span>{first.label()}</span>
      </Tab>
      <span class="sheet-tabs__divider" aria-hidden="true">
        |
      </span>
      <Tab tab={second}>
        <span>{second.label()}</span>
        {second.icon()}
      </Tab>
      <span class="sheet-tabs__underline" aria-hidden="true" ref={underline.indicatorRef} />
    </div>
  );
}

export function SheetPanes<K extends string>(props: {
  tabs: SheetTabPair<K>;
  active: K;
  children: (id: K) => JSX.Element;
}) {
  const [first, second] = props.tabs;

  const Pane = (p: { tab: SheetTab<K> }) => (
    <div
      class="sheet-panes__pane"
      role="tabpanel"
      aria-label={p.tab.label()}
      inert={props.active !== p.tab.id}
    >
      {props.children(p.tab.id)}
    </div>
  );

  return (
    <div class="sheet-panes">
      <div
        class={["sheet-panes__strip", { "sheet-panes__strip--second": props.active === second.id }]}
      >
        <Pane tab={first} />
        <Pane tab={second} />
      </div>
    </div>
  );
}
