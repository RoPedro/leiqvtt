import type { JSX } from "@solidjs/web";
import { createEffect, createSignal, For, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import type { Role } from "../session";
import { tabletop } from "../tabletop";
import { ariaBool } from "./aria";
import { DicePanel } from "./DicePanel";
import { DiceIcon, RulerIcon, ScenesIcon, SelectIcon } from "./icons";
import { ScenesPanel } from "./ScenesPanel";
import { createSlidingIndicator } from "./slidingIndicator";

type ToolId = "select" | "ruler" | "dice" | "scenes";

interface Tool {
  id: ToolId;
  label: () => string;
  icon: () => JSX.Element;
  /** The panel it opens above the bar. */
  panel?: string;
}

const DICE_PANEL_ID = "dice-panel";
const SCENES_PANEL_ID = "scenes-panel";

const GENERAL_TOOLS: Tool[] = [
  { id: "select", label: () => m.tool_select(), icon: () => <SelectIcon /> },
  { id: "ruler", label: () => m.tool_ruler(), icon: () => <RulerIcon /> },
  { id: "dice", label: () => m.tool_dice(), icon: () => <DiceIcon />, panel: DICE_PANEL_ID },
];

/**
 * After the divider: the GM's tools (fog and layers come later). Players get Scenes too, to
 * open the public ones.
 */
const SCENE_TOOLS: Tool[] = [
  {
    id: "scenes",
    label: () => m.tool_scenes(),
    icon: () => <ScenesIcon />,
    panel: SCENES_PANEL_ID,
  },
];

/**
 * Canvas tools, floating at the bottom center: general ones, a divider, then the GM's. The
 * highlight behind the active tool slides to the newly selected one. Dice and Scenes open a
 * panel above the bar; the other tools don't do anything yet.
 */
export function ToolsBar(props: { gameId?: string | undefined; role: Role }) {
  const [active, setActive] = createSignal<ToolId>("select");
  // Selecting is the only tool that uses the map so far; with the others a drag moves it.
  createEffect(
    () => ({ table: tabletop(), selecting: active() === "select" }),
    ({ table, selecting }) => table?.setTool(selecting ? "select" : "move"),
  );
  const slider = createSlidingIndicator(active, "select");
  const buttons = new Map<ToolId, HTMLButtonElement>();
  /** Back to the selector, with the focus on the button that opened the panel. */
  const closePanel = (id: ToolId) => {
    setActive("select");
    buttons.get(id)?.focus();
  };

  const toolButton = (tool: Tool) => (
    <button
      type="button"
      class="tools-bar__tool"
      aria-pressed={ariaBool(active() === tool.id)}
      title={tool.label()}
      aria-controls={tool.panel}
      aria-expanded={tool.panel ? ariaBool(active() === tool.id) : undefined}
      ref={(el) => {
        slider.itemRef(tool.id)(el);
        buttons.set(tool.id, el);
      }}
      onClick={() => setActive(tool.id)}
    >
      {tool.icon()}
      <span class="tools-bar__label">{tool.label()}</span>
    </button>
  );

  return (
    <div class="tools-dock">
      {/* One on top of the other, so a closed panel takes no room from the open one. */}
      <div class="tools-dock__panels">
        <DicePanel
          id={DICE_PANEL_ID}
          open={active() === "dice"}
          gameId={props.gameId}
          onClose={() => closePanel("dice")}
        />
        <Show when={props.gameId}>
          {(gameId) => (
            <ScenesPanel
              id={SCENES_PANEL_ID}
              open={active() === "scenes"}
              gameId={gameId()}
              role={props.role}
              onClose={() => closePanel("scenes")}
            />
          )}
        </Show>
      </div>
      <div class="tools-bar" role="toolbar" aria-label={m.tools_label()} ref={slider.containerRef}>
        <span class="tools-bar__indicator" aria-hidden="true" ref={slider.indicatorRef} />
        <For each={GENERAL_TOOLS}>{toolButton}</For>
        <Show when={props.gameId}>
          <span class="tools-bar__divider" aria-hidden="true" />
          <For each={SCENE_TOOLS}>{toolButton}</For>
        </Show>
      </div>
    </div>
  );
}
