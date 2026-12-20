import { For } from "solid-js";
import { openDocuments, useGameDocuments } from "../documents";
import type { Role } from "../session";
import { DocumentWindow } from "./DocumentWindow";

/** Open document windows, over the whole game screen. Also keeps the game's documents. */
export function DocumentLayer(props: { gameId: string; role: Role }) {
  useGameDocuments(props.gameId);
  return (
    <div class="doc-layer">
      <For
        each={openDocuments()}
        keyed={(window) =>
          window.temporary ? `temporary:${window.id}:${window.temporary.closesAt}` : window.id
        }
      >
        {(window) => <DocumentWindow window={window()} gameId={props.gameId} role={props.role} />}
      </For>
    </div>
  );
}
