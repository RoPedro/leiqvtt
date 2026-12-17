import type { JSX } from "@solidjs/web";
import { onSettled } from "solid-js";
import { m } from "../paraglide/messages.js";

/**
 * A modal dialog built on <dialog>: the browser handles focus, Escape and the backdrop.
 * Mount it to open it; it calls `onClose` when the user closes it, and the parent unmounts it.
 */
export function Modal(props: { title: string; onClose: () => void; children: JSX.Element }) {
  let dialog!: HTMLDialogElement;
  onSettled(() => {
    if (!dialog.open) dialog.showModal();
  });

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: backdrop click is a mouse shortcut; <dialog> already closes on Escape and has a close button.
    <dialog
      ref={dialog}
      class="modal"
      aria-label={props.title}
      onClose={() => props.onClose()}
      onClick={(event) => {
        if (event.target === dialog) dialog.close(); // click on the backdrop
      }}
    >
      <div class="modal__body">
        <header class="modal__header">
          <h2 class="modal__title">{props.title}</h2>
          <button
            type="button"
            class="icon-button"
            aria-label={m.dialog_close()}
            title={m.dialog_close()}
            onClick={() => dialog.close()}
          >
            ×
          </button>
        </header>
        {props.children}
      </div>
    </dialog>
  );
}
