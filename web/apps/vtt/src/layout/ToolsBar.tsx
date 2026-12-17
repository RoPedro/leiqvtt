import type { JSX } from "@solidjs/web";
import { createSignal, For } from "solid-js";
import { m } from "../paraglide/messages.js";
import { ariaBool } from "./aria";
import { DiceIcon, RulerIcon, SelectIcon } from "./icons";
import { createSlidingIndicator } from "./slidingIndicator";

type ToolId = "select" | "ruler" | "dice";

const TOOLS: { id: ToolId; label: () => string; icon: () => JSX.Element }[] = [
  { id: "select", label: () => m.tool_select(), icon: () => <SelectIcon /> },
  { id: "ruler", label: () => m.tool_ruler(), icon: () => <RulerIcon /> },
  { id: "dice", label: () => m.tool_dice(), icon: () => <DiceIcon /> },
];

/**
 * Canvas tools, floating at the bottom center. Only the selection works for now.
 * The highlight behind the active tool slides to the newly selected one.
 */
export function ToolsBar() {
  const [active, setActive] = createSignal<ToolId>("select");
  const slider = createSlidingIndicator(active, "select");

  return (
    <div class="tools-bar" role="toolbar" aria-label={m.tools_label()} ref={slider.containerRef}>
      <span class="tools-bar__indicator" aria-hidden="true" ref={slider.indicatorRef} />
      <For each={TOOLS}>
        {(tool) => (
          <button
            type="button"
            class="tools-bar__tool"
            aria-pressed={ariaBool(active() === tool.id)}
            title={tool.label()}
            ref={slider.itemRef(tool.id)}
            onClick={() => setActive(tool.id)}
          >
            {tool.icon()}
            <span class="tools-bar__label">{tool.label()}</span>
          </button>
        )}
      </For>
    </div>
  );
}
