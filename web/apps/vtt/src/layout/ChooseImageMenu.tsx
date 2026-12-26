import { createSignal, Show } from "solid-js";
import { IMAGE_TYPES } from "../images";
import { m } from "../paraglide/messages.js";
import { ChevronIcon } from "./icons";

/** "Choose image ▾": opens on hover, click or keyboard; upload a file or pick from Assets. */
export function ChooseImageMenu(props: {
  label: string;
  /** While an upload runs: one at a time. */
  disabled: boolean;
  onFile: (file: File) => void;
  onPickAsset: () => void;
}) {
  const [open, setOpen] = createSignal(false);
  let input!: HTMLInputElement;
  const choose = (action: () => void) => {
    setOpen(false);
    action();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: hover opening is a mouse convenience; the button opens the menu from the keyboard
    <div
      class="new-doc"
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocusOut={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") setOpen(false);
      }}
    >
      {/* A click never closes it: with a mouse, hovering has just opened it. */}
      <button
        type="button"
        class="btn btn--small"
        aria-haspopup="menu"
        aria-expanded={open() && !props.disabled ? "true" : "false"}
        disabled={props.disabled}
        onClick={() => setOpen(true)}
      >
        {props.label}
        <ChevronIcon direction="down" />
      </button>
      {/* Outside the menu, which is gone by the time a file is chosen. */}
      <input
        ref={input}
        type="file"
        accept={IMAGE_TYPES}
        hidden
        disabled={props.disabled}
        onChange={(event) => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = "";
          if (file) props.onFile(file);
        }}
      />
      <Show when={open() && !props.disabled}>
        <div class="new-doc__menu new-doc__menu--start" role="menu">
          <button
            type="button"
            role="menuitem"
            class="new-doc__item"
            onClick={() => choose(() => input.click())}
          >
            {m.document_image_upload()}
          </button>
          <button
            type="button"
            role="menuitem"
            class="new-doc__item"
            onClick={() => choose(props.onPickAsset)}
          >
            {m.document_image_from_assets()}
          </button>
        </div>
      </Show>
    </div>
  );
}
