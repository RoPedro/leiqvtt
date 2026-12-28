import { Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { useGameScenes } from "../scenes";
import { currentRole, type Role } from "../session";
import { ChatPanel } from "./ChatPanel";
import { DocumentLayer } from "./DocumentLayer";
import { FloatingPanel } from "./FloatingPanel";
import { ImageMenu } from "./ImageMenu";
import { RightPanel } from "./RightPanel";
import { SceneCanvas, SceneNotice } from "./SceneStage";
import { ToolsBar } from "./ToolsBar";
import { ZoomControls } from "./ZoomControls";

/**
 * The in-game screen (docs/TODO.md §4): the canvas fills the stage, floating panels and the
 * tools bar sit on top of it, and the right sidebar is a fixed column. `gameId` is missing in the layout mockup.
 */
export function Shell(props: { gameId?: string | undefined }) {
  const role = currentRole();
  return (
    <div class="vtt">
      <main class="stage">
        <Show
          when={props.gameId}
          keyed
          fallback={
            <div class="stage__canvas">
              <p class="stage__placeholder">{m.canvas_placeholder()}</p>
            </div>
          }
        >
          {(gameId) => <GameScene gameId={gameId} role={role} />}
        </Show>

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
              <Show
                when={props.gameId}
                keyed
                fallback={<p class="placeholder">{m.chat_mockup_note()}</p>}
              >
                {(gameId) => <ChatPanel gameId={gameId} />}
              </Show>
            </FloatingPanel>
          </div>

          <Show when={props.gameId} keyed>
            {(gameId) => (
              <div class="stage__top">
                <SceneNotice role={role} gameId={gameId} />
              </div>
            )}
          </Show>
          <ToolsBar gameId={props.gameId} role={role} />
          <ZoomControls />
        </div>
      </main>

      <RightPanel role={role} gameId={props.gameId} />

      <Show when={props.gameId} keyed>
        {(gameId) => <DocumentLayer gameId={gameId} role={role} />}
      </Show>
      <Show when={role === "gm" && props.gameId} keyed>
        {(gameId) => <ImageMenu gameId={gameId} />}
      </Show>
    </div>
  );
}

/** Keeps the game's scenes, and shows the one being viewed. */
function GameScene(props: { gameId: string; role: Role }) {
  useGameScenes(props.gameId);
  return <SceneCanvas role={props.role} gameId={props.gameId} />;
}
