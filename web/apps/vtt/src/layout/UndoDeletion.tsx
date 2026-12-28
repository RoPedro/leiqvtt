import { createEffect, createMemo, createSignal, Show } from "solid-js";
import { m } from "../paraglide/messages.js";
import { sceneList } from "../scenes";

/** The longest scene name shown whole, in characters. */
const NAME_SHOWN = 25;

function trimmed(name: string): string {
  const characters = [...name];
  return characters.length > NAME_SHOWN ? `${characters.slice(0, NAME_SHOWN).join("")}...` : name;
}

interface Offer {
  readonly name: string;
  /** On the page's clock (`performance.now`). */
  readonly until: number;
  /** The whole time there was, in milliseconds. */
  readonly total: number;
}

/**
 * Brings back the scene deleted last, while there is time: the border runs out with it, and then
 * the server erases the scene. The server sets the time (`UNDO_SCENE_TTL` in scenes.rs). Other
 * changes to the list are undone with Ctrl+Z only.
 */
export function UndoDeletion(props: { busy: boolean; onUndo: () => void }) {
  const offer = createMemo<Offer | undefined>(
    () => {
      const undo = sceneList().gm?.undo;
      if (!undo?.expires) return undefined;
      const { left_ms, total_ms } = undo.expires;
      return { name: undo.scene_name ?? "", until: performance.now() + left_ms, total: total_ms };
    },
    {
      // The list comes again with every change to it: the same deletion keeps its clock.
      equals: (a, b) =>
        a === b || (!!a && !!b && a.name === b.name && Math.abs(a.until - b.until) < 1000),
    },
  );
  const [expired, setExpired] = createSignal<Offer | undefined>();
  createEffect(
    () => offer(),
    (now) => {
      if (!now) return;
      const timer = setTimeout(() => setExpired(now), Math.max(0, now.until - performance.now()));
      return () => clearTimeout(timer);
    },
  );
  const shown = () => {
    const now = offer();
    return now === expired() ? undefined : now;
  };
  return (
    <Show when={shown()} keyed>
      {(now) => (
        <button
          type="button"
          class="btn btn--small undo-deletion"
          disabled={props.busy}
          title={m.undo_shortcut()}
          onClick={() => props.onUndo()}
        >
          {m.scene_undo_deleted({ name: trimmed(now.name) })}
          <svg class="undo-deletion__time" aria-hidden="true">
            <rect
              width="100%"
              height="100%"
              rx="6.5"
              // Measured along the border: the time left goes at the same speed on every side,
              // however wide the text makes the button.
              pathLength="1"
              // Not a `style` attribute: the server's Content-Security-Policy forbids those.
              ref={(border) => {
                const age = now.until - now.total - performance.now();
                border.style.animationDuration = `${now.total}ms`;
                border.style.animationDelay = `${Math.round(age)}ms`;
              }}
            />
          </svg>
        </button>
      )}
    </Show>
  );
}
