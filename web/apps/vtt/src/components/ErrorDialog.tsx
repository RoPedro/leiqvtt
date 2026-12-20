import { m } from "../paraglide/messages.js";
import { Modal } from "./Modal";

/** A problem the user must acknowledge (same look as the delete and archive dialogs). */
export function ErrorDialog(props: { title: string; message: string; onClose: () => void }) {
  let ok!: HTMLButtonElement;
  return (
    <Modal title={props.title} onClose={props.onClose}>
      <form
        class="form"
        method="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          ok.closest("dialog")?.close();
        }}
      >
        <p role="alert">{props.message}</p>
        <div class="doc-editor__buttons">
          <button ref={ok} type="submit" class="btn btn--primary" autofocus>
            {m.dialog_ok()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
