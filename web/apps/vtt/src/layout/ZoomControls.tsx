import { Show } from "solid-js";
import { locale } from "../i18n";
import { m } from "../paraglide/messages.js";
import { viewedScene } from "../scenes";
import { tabletop, tabletopZoom } from "../tabletop";
import { FitIcon, MinusIcon, PlusIcon } from "./icons";

const STEP = 1.25;
/** The renderer's limits (`MIN_ZOOM`, `MAX_ZOOM`), not imported so it still loads lazily. */
const MIN = Math.log2(0.15);
const MAX = Math.log2(5);

/** The map's own zoom, at the bottom right of the canvas (docs/TODO.md §3.5). */
export function ZoomControls() {
  const percent = () =>
    new Intl.NumberFormat(locale(), { style: "percent" }).format(tabletopZoom());
  return (
    <Show when={tabletop() && viewedScene()}>
      <fieldset class="zoom-controls" aria-label={m.zoom_label()}>
        <button
          type="button"
          class="icon-button"
          aria-label={m.zoom_out()}
          title={m.zoom_out()}
          onClick={() => tabletop()?.zoomBy(1 / STEP)}
        >
          <MinusIcon />
        </button>
        {/* Logarithmic: each bit of the slider zooms by the same factor. */}
        <input
          class="zoom-controls__slider"
          type="range"
          min={MIN}
          max={MAX}
          step="any"
          value={Math.log2(tabletopZoom())}
          aria-label={m.zoom_label()}
          aria-valuetext={percent()}
          onInput={(event) => tabletop()?.zoomTo(2 ** event.currentTarget.valueAsNumber)}
        />
        <button
          type="button"
          class="icon-button"
          aria-label={m.zoom_in()}
          title={m.zoom_in()}
          onClick={() => tabletop()?.zoomBy(STEP)}
        >
          <PlusIcon />
        </button>
        <button
          type="button"
          class="icon-button zoom-controls__percent"
          aria-label={m.zoom_reset({ zoom: percent() })}
          title={m.zoom_reset({ zoom: percent() })}
          onClick={() => tabletop()?.zoomTo(1)}
        >
          {percent()}
        </button>
        <button
          type="button"
          class="icon-button"
          aria-label={m.zoom_fit()}
          title={m.zoom_fit()}
          onClick={() => tabletop()?.fit()}
        >
          <FitIcon />
        </button>
      </fieldset>
    </Show>
  );
}
