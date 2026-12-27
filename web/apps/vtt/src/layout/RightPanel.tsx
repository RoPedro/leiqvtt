import type { JSX } from "@solidjs/web";
import { createSignal, For, Match, Show, Switch, untrack } from "solid-js";
import { Link } from "../components/Link";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { AssetsTab } from "./AssetsTab";
import { ariaBool } from "./aria";
import { CompendiumTab } from "./CompendiumTab";
import { DocumentsTab } from "./DocumentsTab";
import {
  BooksIcon,
  ChevronIcon,
  ClefIcon,
  FileInvoiceIcon,
  PhotoIcon,
  SettingsIcon,
} from "./icons";
import { JukeboxTab } from "./JukeboxTab";
import { clamp, loadBoolean, loadChoice, loadNumber, save } from "./persist";
import { ServerStatus } from "./ServerStatus";
import { SettingsTab } from "./SettingsTab";
import { createSlidingIndicator } from "./slidingIndicator";

type TabId = "documents" | "assets" | "compendium" | "jukebox" | "settings";

const TAB_IDS: readonly TabId[] = ["documents", "assets", "compendium", "jukebox", "settings"];

/** Assets is the GM's until players can upload (docs/TODO.md §9). */
function tabsFor(role: Role): readonly TabId[] {
  return role === "gm" ? TAB_IDS : TAB_IDS.filter((id) => id !== "assets");
}

interface TabInfo {
  /** Shown as the tooltip and accessible name; the tab itself shows only the icon. */
  label: () => string;
  icon: () => JSX.Element;
  /** Placeholder description, for tabs that have no content yet. */
  description?: () => string;
}

const TABS: Record<TabId, TabInfo> = {
  documents: {
    label: () => m.tab_documents(),
    icon: () => <FileInvoiceIcon />,
    description: () => m.tab_documents_description(),
  },
  assets: {
    label: () => m.tab_assets(),
    icon: () => <PhotoIcon />,
    description: () => m.tab_assets_description(),
  },
  compendium: {
    label: () => m.tab_compendium(),
    icon: () => <BooksIcon />,
    description: () => m.tab_compendium_description(),
  },
  jukebox: {
    label: () => m.tab_jukebox(),
    icon: () => <ClefIcon />,
    description: () => m.tab_jukebox_description(),
  },
  settings: { label: () => m.tab_settings(), icon: () => <SettingsIcon /> },
};

const MIN_WIDTH = 280;
const MAX_WIDTH = 720;
const DEFAULT_WIDTH = 360;
const KEY_STEP = 24;

/** Largest width allowed right now: never more than 60% of the window. */
function maxWidth(): number {
  return Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, window.innerWidth * 0.6));
}

/**
 * Fixed right sidebar: tab bar + tab content. Resizable horizontally from its left edge and
 * collapsible to a thin rail; not movable (docs/TODO.md §4).
 */
export function RightPanel(props: { role: Role; gameId?: string | undefined }) {
  const [width, setWidth] = createSignal(
    loadNumber("sidebar.width", DEFAULT_WIDTH, MIN_WIDTH, MAX_WIDTH),
  );
  const [collapsed, setCollapsed] = createSignal(loadBoolean("sidebar.collapsed", false));
  const initialTab = untrack(() => loadChoice("sidebar.tab", tabsFor(props.role), "documents"));
  const [tab, setTab] = createSignal<TabId>(initialTab);
  const [resizing, setResizing] = createSignal(false);
  // Underline under the selected tab, sliding between tabs.
  const underline = createSlidingIndicator(tab, initialTab);

  let drag: { x: number; width: number } | undefined;
  let current = DEFAULT_WIDTH;

  const applyWidth = (next: number) => {
    current = clamp(next, MIN_WIDTH, maxWidth());
    setWidth(current);
  };

  const onPointerDown = (event: PointerEvent) => {
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    current = width();
    drag = { x: event.clientX, width: current };
    setResizing(true);
  };

  const onPointerMove = (event: PointerEvent) => {
    // The handle is on the left edge: dragging left makes the panel wider.
    if (drag) applyWidth(drag.width - (event.clientX - drag.x));
  };

  const onPointerUp = () => {
    if (!drag) return;
    drag = undefined;
    setResizing(false);
    save("sidebar.width", current);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const delta = { ArrowLeft: KEY_STEP, ArrowRight: -KEY_STEP }[event.key];
    if (delta === undefined) return;
    event.preventDefault();
    applyWidth(width() + delta);
    save("sidebar.width", current);
  };

  const setCollapsedAndSave = (next: boolean) => {
    setCollapsed(next);
    save("sidebar.collapsed", next);
  };

  const selectTab = (next: TabId) => {
    setTab(next);
    save("sidebar.tab", next);
    if (collapsed()) setCollapsedAndSave(false);
  };

  const toggleLabel = () =>
    collapsed()
      ? m.panel_expand({ panel: m.sidebar_label() })
      : m.panel_collapse({ panel: m.sidebar_label() });

  return (
    <aside
      class={{
        sidebar: true,
        "sidebar--collapsed": collapsed(),
        "sidebar--resizing": resizing(),
      }}
      style={{ width: collapsed() ? "var(--sidebar-rail-width)" : `${width()}px` }}
      aria-label={m.sidebar_label()}
    >
      <Show when={!collapsed()}>
        {/* biome-ignore lint/a11y/useSemanticElements: a focusable separator is the ARIA pattern for a resizable splitter */}
        <div
          class="sidebar__resizer"
          role="separator"
          aria-orientation="vertical"
          aria-label={m.panel_resize({ panel: m.sidebar_label() })}
          aria-valuemin={MIN_WIDTH}
          aria-valuemax={MAX_WIDTH}
          aria-valuenow={Math.round(width())}
          tabindex="0"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
          onKeyDown={onKeyDown}
        />
      </Show>

      <button
        type="button"
        class="icon-button sidebar__toggle"
        aria-expanded={ariaBool(!collapsed())}
        aria-label={toggleLabel()}
        title={toggleLabel()}
        onClick={() => setCollapsedAndSave(!collapsed())}
      >
        <ChevronIcon direction={collapsed() ? "left" : "right"} />
      </button>

      {/* Full content keeps its width while the sidebar animates, so it slides out of view
          instead of reflowing. It stays mounted (inert) when collapsed. */}
      <div class="sidebar__inner" style={{ width: `${width()}px` }} inert={collapsed()}>
        <div class="sidebar__top">
          <div class="sidebar__tabs" role="tablist" ref={underline.containerRef}>
            <span class="sidebar__tab-underline" aria-hidden="true" ref={underline.indicatorRef} />
            <For each={tabsFor(props.role)}>
              {(id) => (
                <button
                  type="button"
                  role="tab"
                  id={`tab-${id}`}
                  class={{ sidebar__tab: true, "sidebar__tab--end": id === "settings" }}
                  aria-selected={ariaBool(tab() === id)}
                  aria-controls="sidebar-tabpanel"
                  ref={underline.itemRef(id)}
                  aria-label={TABS[id].label()}
                  title={TABS[id].label()}
                  onClick={() => selectTab(id)}
                >
                  {TABS[id].icon()}
                </button>
              )}
            </For>
          </div>
        </div>

        <div
          class="sidebar__content"
          role="tabpanel"
          id="sidebar-tabpanel"
          aria-labelledby={`tab-${tab()}`}
        >
          <Switch>
            <Match when={tab() === "settings"}>
              <SettingsTab gameId={props.gameId} role={props.role} />
            </Match>
            <Match when={tab() === "jukebox"}>
              <JukeboxTab role={props.role} />
            </Match>
            <Match when={tab() === "documents"}>
              <DocumentsTab gameId={props.gameId} role={props.role} />
            </Match>
            <Match when={tab() === "assets"}>
              <AssetsTab gameId={props.gameId} />
            </Match>
            <Match when={tab() === "compendium"}>
              <CompendiumTab gameId={props.gameId} role={props.role} />
            </Match>
          </Switch>
        </div>

        <footer class="sidebar__footer">
          <Show when={props.role === "gm"}>
            <Link href="/games" class="link-button">
              {m.back_to_games()}
            </Link>
          </Show>
          <ServerStatus />
        </footer>
      </div>

      {/* Collapsed rail: one button per tab, which reopens the sidebar on that tab. */}
      <div class="sidebar__rail" inert={!collapsed()}>
        <For each={tabsFor(props.role)}>
          {(id) => (
            <button
              type="button"
              class="sidebar__rail-tab"
              title={TABS[id].label()}
              aria-label={TABS[id].label()}
              onClick={() => selectTab(id)}
            >
              {TABS[id].icon()}
            </button>
          )}
        </For>
      </div>
    </aside>
  );
}
