import { For, onSettled } from "solid-js";
import { openDocuments, useGameDocuments } from "../documents";
import type { Role } from "../session";
import { ActionEditorWindow } from "../sheet/ActionEditorWindow";
import { actionEditors, closeAllActionEditors } from "../sheet/actionEditors";
import { DocumentWindow } from "./DocumentWindow";

/** Open document windows, over the whole game screen. Also keeps the game's documents. */
export function DocumentLayer(props: { gameId: string; role: Role }) {
  useGameDocuments(props.gameId);
  // Editors belong to this game's sheets: leaving the game closes them.
  onSettled(() => () => closeAllActionEditors());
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
      <For each={actionEditors()} keyed={(editor) => editor.key}>
        {(editor) => <ActionEditorWindow editor={editor()} />}
      </For>
    </div>
  );
}
