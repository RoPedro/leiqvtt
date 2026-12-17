import type { JSX } from "@solidjs/web";
import { createSignal, For } from "solid-js";
import { m } from "../paraglide/messages.js";
import { ariaBool } from "./aria";
import { DicePanel } from "./DicePanel";
import { DiceIcon, RulerIcon, SelectIcon } from "./icons";
import { createSlidingIndicator } from "./slidingIndicator";

type ToolId = "select" | "ruler" | "dice";

const TOOLS: { id: ToolId; label: () => string; icon: () => JSX.Element }[] = [
  { id: "select", label: () => m.tool_select(), icon: () => <SelectIcon /> },
  { id: "ruler", label: () => m.tool_ruler(), icon: () => <RulerIcon /> },
  { id: "dice", label: () => m.tool_dice(), icon: () => <DiceIcon /> },
];

const DICE_PANEL_ID = "dice-panel";

/**
 * Canvas tools, floating at the bottom center. The highlight behind the active tool slides
 * to the newly selected one. Dice opens the dice roller above the bar; the other tools
 * don't do anything yet.
 */
export function ToolsBar(props: { gameId?: string | undefined }) {
  const [active, setActive] = createSignal<ToolId>("select");
  const slider = createSlidingIndicator(active, "select");
  let diceButton: HTMLButtonElement | undefined;

  return (
    <div class="tools-dock">
      <DicePanel
        id={DICE_PANEL_ID}
        open={active() === "dice"}
        gameId={props.gameId}
        onClose={() => {
          setActive("select");
          diceButton?.focus();
        }}
      />
      <div class="tools-bar" role="toolbar" aria-label={m.tools_label()} ref={slider.containerRef}>
        <span class="tools-bar__indicator" aria-hidden="true" ref={slider.indicatorRef} />
        <For each={TOOLS}>
          {(tool) => (
            <button
              type="button"
              class="tools-bar__tool"
              aria-pressed={ariaBool(active() === tool.id)}
              title={tool.label()}
              aria-controls={tool.id === "dice" ? DICE_PANEL_ID : undefined}
              aria-expanded={tool.id === "dice" ? ariaBool(active() === "dice") : undefined}
              ref={(el) => {
                slider.itemRef(tool.id)(el);
                if (tool.id === "dice") diceButton = el;
              }}
              onClick={() => setActive(tool.id)}
            >
              {tool.icon()}
              <span class="tools-bar__label">{tool.label()}</span>
            </button>
          )}
        </For>
      </div>
    </div>
  );
}
