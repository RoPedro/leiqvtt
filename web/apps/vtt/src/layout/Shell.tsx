import { m } from "../paraglide/messages.js";
import { mockupRole } from "../session";
import { FloatingPanel } from "./FloatingPanel";
import { RightPanel } from "./RightPanel";
import { ToolsBar } from "./ToolsBar";

/**
 * The in-game screen (docs/TODO.md §4): the canvas fills the stage, floating panels and the
 * tools bar sit on top of it, and the right sidebar is a fixed column. `gameId` is missing in the layout mockup.
 */
export function Shell(props: { gameId?: string | undefined }) {
  const role = mockupRole();
  return (
    <div class="vtt">
      <main class="stage">
        {/* Placeholder until the PixiJS tabletop renderer (web/packages/tabletop) exists. */}
        <div class="stage__canvas" role="img" aria-label={m.canvas_label()}>
          <p class="stage__placeholder">{m.canvas_placeholder()}</p>
        </div>

        <div class="stage__overlay">
          <div class="stage__left">
            <FloatingPanel
              id="initiative"
              title={m.initiative_title()}
              baseWidth={280}
              baseHeight={300}
            >
              <p class="placeholder">{m.initiative_empty()}</p>
            </FloatingPanel>

            <FloatingPanel
              id="chat"
              title={m.chat_title()}
              baseWidth={280}
              baseHeight={340}
              grip="top-right"
            >
              <div class="chat">
                <div class="chat__log">
                  <p class="placeholder">{m.chat_empty()}</p>
                </div>
                <form class="chat__form" onSubmit={(event) => event.preventDefault()}>
                  <input
                    class="chat__input"
                    type="text"
                    placeholder={m.chat_input_placeholder()}
                    aria-label={m.chat_input_placeholder()}
                    disabled
                  />
                  <button type="submit" class="chat__send" disabled>
                    {m.chat_send()}
                  </button>
                </form>
              </div>
            </FloatingPanel>
          </div>

          <ToolsBar gameId={props.gameId} />
        </div>
      </main>

      <RightPanel role={role} />
    </div>
  );
}
