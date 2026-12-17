import { Show } from "solid-js";
import {
  effectiveVolume,
  localVolume,
  masterVolume,
  setLocalVolume,
  setMasterVolume,
} from "../jukebox/volume";
import { m } from "../paraglide/messages.js";
import { getLocale } from "../paraglide/runtime.js";
import type { Role } from "../session";

function formatPercent(fraction: number): string {
  return new Intl.NumberFormat(getLocale(), { style: "percent", maximumFractionDigits: 0 }).format(
    fraction,
  );
}

/**
 * Jukebox tab. Volume only for now; the player itself comes later (docs/TODO.md §2).
 * The GM sees the master volume (for the whole table) and their own local volume; players
 * see only their own, labeled just "Volume".
 */
export function JukeboxTab(props: { role: Role }) {
  return (
    <div class="jukebox">
      <h2 class="sidebar__heading">{m.tab_jukebox()}</h2>
      <p class="muted">{m.tab_jukebox_description()}</p>

      <section class="jukebox__volumes">
        <Show when={props.role === "gm"}>
          <VolumeSlider
            id="jukebox-master-volume"
            label={m.jukebox_master_volume()}
            hint={m.jukebox_master_volume_hint()}
            value={masterVolume()}
            onChange={setMasterVolume}
          />
        </Show>
        <VolumeSlider
          id="jukebox-local-volume"
          label={props.role === "gm" ? m.jukebox_local_volume() : m.jukebox_volume()}
          hint={m.jukebox_local_volume_hint()}
          value={localVolume()}
          onChange={setLocalVolume}
        />
        <p class="jukebox__effective">
          {m.jukebox_effective_volume({ percent: formatPercent(effectiveVolume()) })}
        </p>
      </section>

      <p class="placeholder">{m.panel_coming_soon()}</p>
    </div>
  );
}

function VolumeSlider(props: {
  id: string;
  label: string;
  hint: string;
  /** 0–1 */
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <div class="volume">
      <div class="volume__head">
        <label class="settings__label" for={props.id}>
          {props.label}
        </label>
        <output class="volume__value" for={props.id}>
          {formatPercent(props.value)}
        </output>
      </div>
      <input
        id={props.id}
        class="volume__slider"
        type="range"
        min="0"
        max="100"
        step="1"
        value={Math.round(props.value * 100)}
        aria-valuetext={formatPercent(props.value)}
        style={{ "--fill": `${props.value * 100}%` }}
        onInput={(event) => props.onChange(Number(event.currentTarget.value) / 100)}
      />
      <span class="settings__hint">{props.hint}</span>
    </div>
  );
}
