# leiqvtt — Feature Backlog

Feature requirements gathered so far. This file says **what** we want and records
the design notes and open questions found while writing it down. **How** the
system is built lives in [ARCHITECTURE.md](ARCHITECTURE.md). When a feature here
is designed in detail, move the design into ARCHITECTURE.md and link back.

Supported game system: **D&D 5e only (for now).**

---

## 1. Compendium imports (the main feature)

Like Fight Club 5e and Game Master 5e, leiqvtt should load rulesets and homebrew
from **text-based database files**. The GM imports a file, and its contents
(monsters, spells, items, classes, …) become searchable, usable data in the VTT.

### Requirements

- [ ] Import compendium files in the **FightClub5eXML** format
      (reference: <https://github.com/vidalvanbergen/FightClub5eXML>).
- [ ] Support both official/SRD content and **homebrew** files.
- [ ] Each import is a **source** that can be enabled or disabled per campaign,
      re-imported (to update it), or deleted.
- [ ] Browse and search the compendium in a panel: by name, type, CR, spell level,
      school, class, and so on.
- [ ] Use entries in play:
  - [ ] Drag a **monster** onto the canvas to create a token linked to its stat block.
  - [ ] Show **stat blocks**, **spell cards** and **item cards** in the UI.
  - [ ] Make attacks and rolls clickable (`<attack>` and `<roll>` data run through the
        server-side dice roller).
- [ ] Handle errors well: a file with bad entries imports what it can and reports
      each skipped entry with a reason and its line number.

### Reference format notes (FightClub5eXML)

Summarized from the repository's `SOURCES.md` and `Utilities/compendium.xsd`.

- **Compiled compendium** (the importable file): root `<compendium version="5" auto_indent="NO">`.
  Top-level entries: `item`, `race`, `class`, `feat`, `background`, `spell`, `monster`.
- **Repository layout:** `Sources/` holds per-book XML. `Collections/` holds files that
  pull sources together with **XInclude** (`<collection>` + `<xi:include …>`), compiled
  into a compendium by `xsltproc` and `Utilities/merge.xslt`. Collections are **not**
  importable as they are.
- **monster:** `name, size (T/S/M/L/H/G), type, alignment, ac, hp, speed, init,
  str…cha, save, skill, vulnerable, resist, immune, conditionImmune, senses, passive,
  languages, cr, trait/action/reaction/legendary, spells, slots, description, environment`.
  Actions contain `name`, an optional `recharge`, `text` and `attack` as
  `label|bonus|damage` (for example `Bite|+14|2d10+8`). Some fields are free text
  that needs parsing (`ac` is like `"19 (natural armor)"`, `hp` is like `"256 (19d12+133)"`).
- **spell:** `name, level, school (A/C/D/EN/EV/I/N/T), ritual, time, range, components,
  duration, classes, text, roll`. Rolls can use tokens (`SPELL`, `PROF`, `STR`…, `%0–%10`).
- **class:** `name, hd, proficiency, numSkills, armor, weapons, tools, wealth,
  spellAbility, slotsReset` plus `autolevel level="N"` entries containing
  `slots` (comma list starting with cantrips), `feature` (with `optional="YES"` for
  subclass options) and `counter` (name, value, reset).
- **item:** `name, detail, type (LA/MA/HA/S/M/R/A/RD/ST/WD/RG/P/SC/W/G/$), magic, value,
  weight, ac, strength, stealth, dmg1, dmg2, dmgType, property, range, text,
  modifier[category], roll`.
- **race / feat / background:** `name`, plus proficiencies, ability modifiers,
  traits and prerequisites.
- An XSD exists (`Utilities/compendium.xsd`) and is useful as a reference for
  validation and tests.

### Design notes

- [ ] Parse files in a new pure Rust crate, `crates/compendium`. It reads XML into a
      **format-independent internal model** (`Monster`, `Spell`, `Item`, …). FightClub
      XML is the *first importer*, not the storage format. Other formats (JSON or our
      own format, other apps' exports) can be added later as more importers.
- [ ] Keep the **original raw text** of each entry next to the parsed fields, so
      nothing is lost when our model doesn't cover a field yet.
- [ ] Store entries in SQLite, tagged with their source, and use FTS5 for search.
- [ ] Imports run on the server (the GM uploads the file through `/api/v1`). Players
      get entries through the normal API, so hidden-information rules apply
      (for example, players don't see monster stat blocks unless the GM shares them).
- [ ] Start with compiled compendium files only. Importing raw `Sources/` and
      `Collections/` (resolving XInclude) is a possible later feature.
- [ ] Parse inline references such as rolls, attacks and spell names into structured
      links where we can.

### Content and licensing

- [ ] **leiqvtt does not ship non-SRD content.** Users import files they have the
      right to use. The FightClub5eXML repository's MIT license covers its tooling,
      not the D&D book content in it.
- [ ] Shipping or offering an SRD-only compendium by default is possible but
      optional; its license terms need checking first.

### Open questions

- Our own long-term file format: keep FightClub XML as the "native" format, or define
  a leiqvtt JSON/TOML schema and treat XML purely as an import?
- How much rules automation do we want from compendium data: just display and rolls,
  or things like applying class levels to a character sheet?
- Do character sheets use compendium data (race, class, background) from the start?

---

## 2. Jukebox

Playing music for all players should be easy.

### Requirements

- [ ] The GM uploads audio tracks (stored as content-addressed assets) and organizes
      them into **playlists**.
- [ ] **Server music folder:** the server can also read tracks from a local directory set
      by an environment variable (for Docker, a mounted volume), for example
      `LEIQVTT_MUSIC_DIR`. Uploading is the fallback when no folder is configured or it
      is empty.
- [ ] GM controls: play, pause, stop, next and previous track, seek, loop a track or
      playlist, shuffle.
- [ ] Playback is **synchronized for all connected players**, including players who
      join mid-track (they start at the current position).
- [ ] **Volume model:**
  - [ ] The GM sets a **master volume**, broadcast to everyone.
  - [ ] Each user, the GM included, has a **personal volume** stored locally.
  - [ ] Effective volume = `master × personal`. Personal volume is relative to the
        master, so when the GM lowers the master, everyone gets quieter while keeping
        their own balance.
  - [ ] Each user also has a personal mute.
  - [x] Volume sliders in the Jukebox tab (mockup, no audio yet): the GM sees **Master
        volume** and **Local volume**; players see only **Volume** (their local level).
        Try the player view at `/vtt-mockup?role=player`. Master volume is only in memory
        until the server owns jukebox state.

### Design notes

- [ ] The server is authoritative about jukebox state: track, `playing`/`paused`,
      the position anchor (`started_at` server timestamp plus `offset`), and master
      volume. Clients compute the current position as
      `offset + (now − started_at)`, adjusted for clock offset (estimated during the
      WebSocket handshake or with periodic pings), and correct drift above a set
      threshold.
- [ ] Jukebox commands and events go through the normal protocol (commands from the GM,
      events to everyone), scoped to the campaign. Music keeps playing across scene
      changes.
- [ ] **Browser autoplay policy:** a page can't play audio until the user has
      interacted with it. Show an "Enable audio" prompt or button on join, and keep it
      unobtrusive.
- [ ] Use the Web Audio API (a `GainNode` for master × personal), and fade between
      tracks with the fade turned off when `motion: off` is set. Stream tracks with
      HTTP range requests instead of downloading whole files.
- [ ] Possible later: several simultaneous channels (music plus ambience loops plus
      one-shot sound effects), each with its own master and personal volume.

---

## 3. The canvas

### 3.1 Grids

- [ ] Each scene has a grid type: **square**, **hex (pointy-top)**, **hex (flat-top)**,
      or none (gridless).
- [ ] Grid settings: cell size (pixels), offset (to line up with the map image),
      color and opacity, and the distance per cell (for example 5 ft).
- [ ] **Distance unit follows the game data, not the GUI language** (ARCHITECTURE.md
      D-15).
      - [ ] Detect the unit from the campaign's compendium data on import (speeds,
            senses and ranges like `30 ft.`, `darkvision 60 ft.`). FightClub5eXML uses
            feet, so a pt-BR campaign using it still measures in feet (5 ft per square).
      - [ ] The campaign stores that unit (`ft` or `m`) with a default distance per
            cell (5 ft or 1.5 m). New scenes inherit it, and the GM can override it
            per campaign or per scene.
      - [ ] Values are never converted: measurements, ranges, vision and templates
            use the same unit as the data they come from.
      - [ ] Open edge case: what happens if one campaign enables compendiums that use
            different units? For example, warn the GM and use the campaign setting.
- [ ] **Tokens snap to the grid automatically when you drop them.**
      - [ ] Square grid: snap to the cell center. Large creatures (2×2, 3×3, …) snap
            to the cell corners, so the token covers whole cells.
      - [ ] Hex grid: snap to hex centers (using axial/cube coordinates).
      - [ ] Holding a modifier key (Alt) while dropping places the token freely,
            without snapping.
- [ ] Movement measurement while dragging should follow the grid type (for example the
      5e diagonal rule on square grids, which could be a per-scene setting).
- [ ] Grid math (snapping, distance, hex coordinates) goes in a shared Rust crate
      (`crates/geometry` or `crates/model`), so the server can validate moves and a
      native client can reuse it (AGENTS.md rule 7).

### 3.2 Fog of war

Fog is **controlled by the GM**. Each scene has a **fog mode** that the GM can change
at any time:

| Mode | What players see | Typical use |
|------|------------------|-------------|
| **None** | The whole map. No fog at all. | Battle maps, theater of the mind, handouts |
| **Manual** | Only the areas the GM has revealed by hand. | Dungeon crawls where the GM reveals rooms as they're entered; maps with no walls set up |
| **Dynamic** | What the **party's** tokens can see, calculated from **walls, doors and token vision** (plus light, ARCHITECTURE.md §9). Areas seen before stay visible but dimmed ("explored"). | Fully prepped maps with walls |

**All modes**

- [ ] A per-scene `fog_mode` setting: `none` | `manual` | `dynamic`. The GM can switch
      it live, and players' views update immediately.
- [ ] The GM always sees the whole map. Fogged areas are shown to the GM as a
      translucent overlay, with a "view as player" toggle.
- [ ] Unrevealed areas must not leak to players: tokens in fogged areas are not sent
      to them (projection rules, ARCHITECTURE.md §5.5). In `none` mode only the
      per-token hidden flag (§3.3) applies.
- [ ] Fog state is stored on the server per scene and synced live.

**Manual mode**

- [ ] GM tools: reveal or hide areas with a **rectangle**, **polygon** or **brush**,
      plus "reveal all" and "hide all".
- [ ] Revealed areas are stored as a polygon set per scene, shared by all players.

**Dynamic mode**

- [ ] Visibility is calculated from walls (door open/closed, windows) and each token's
      vision settings (range, darkvision), using the shared `crates/geometry` crate.
- [ ] **Shared party vision:** every player sees everything that *any* party token can
      see. The visible area is the union of all party tokens' vision, so if one player
      looks into a room, the whole party sees it.
      - Party tokens are all player-owned tokens in the scene. The GM can also mark
        other tokens (an NPC ally, a familiar, a summon) as party vision sources.
      - Since everyone sees the same thing, the server computes one visible area per
        scene instead of one per player.
- [ ] The explored area is **shared by the party** too: stored once per scene on the
      server, it accumulates over time, and the GM can reset it.
- [ ] The GM can still reveal or hide areas by hand on top of the calculated vision,
      for example to reveal a room seen through a scrying spell.

**Switching modes**

- [ ] Switching between modes never deletes data. Manual reveals and explored areas
      are kept, so switching back restores them.

### 3.3 Layers

- [ ] Layer order, bottom to top: **Map → Tokens**. More layers (grid, fog, effects,
      UI overlays) are rendering layers and not something the user picks.
- [ ] **Hidden tokens:** the GM can toggle a token as hidden.
  - [ ] GM view: the hidden token is drawn **translucent** (for example 40–50% opacity,
        with a "hidden" indicator).
  - [ ] Player view: the token is **not drawn at all**, and its data is never sent to
        players (ARCHITECTURE.md §5.5). Revealing it sends a `token_appeared` event,
        and hiding it again sends `token_vanished`.
- [ ] The GM can put map-like objects (props, doors) on the Map layer and lock the
      layer so nobody moves them by accident.

> Note: ARCHITECTURE.md §8 lists `map`, `objects`, `tokens`, `gm` layers. That list
> should be cut down to match this (Map, Tokens, plus the per-token hidden flag
> replacing a separate `gm` layer) when the architecture is next updated.

### 3.4 Multiple scenes (canvases)

- [ ] A campaign has **multiple scenes**, each with its own map, grid, tokens and fog.
      Example: a city map and a mansion map.
- [ ] The GM can **move players between scenes**. This changes which scene a player
      is *viewing*. It does not move their tokens.
  - [ ] Move everyone at once ("party view"), or move individual players (to split
        the party).
  - [ ] The GM can view any scene without moving players ("preview / prep" mode).
- [ ] When moved, a player's client switches to the new scene: it receives a new
      snapshot and the old scene's data is unloaded.
- [ ] Players can't switch scenes themselves (open question: allow players to view
      scenes the GM has marked "public"?).
- [ ] Scene list management for the GM: create, duplicate, rename, reorder, delete,
      set the map image.
- [ ] The server tracks each player's current scene, and only sends a player events
      for the scene they're viewing, plus campaign-wide streams (chat, dice, jukebox).

### 3.5 Canvas zoom independent of browser zoom

- [ ] The canvas has its **own zoom** (mouse wheel, pinch, keyboard shortcuts, a zoom
      slider and "fit map" / "100%" buttons).
- [ ] **Browser zoom (Ctrl +/−, Ctrl+wheel outside the canvas) scales the UI only,
      never the canvas.**
- [ ] Ctrl+wheel and pinch **over the canvas** go to canvas zoom and must not trigger
      browser zoom (`preventDefault` on `wheel` with `ctrlKey`, and
      `touch-action: none` on the canvas).

> **Open question: how to keep the canvas unaffected by browser zoom.** Not decided yet.
> The notes below are findings so far, not a decision.

**Findings so far**

- No CSS property, meta tag or API excludes a single element from browser zoom.
  Browser zoom changes the size of a CSS pixel relative to physical pixels, and
  everything laid out in CSS pixels scales with it.
- Browsers don't expose the page zoom level directly. Browser zoom shows up as a change
  in `window.devicePixelRatio` (DPR) and in the CSS pixel size of the viewport.
- **Candidate approach:** the canvas only looks zoomed because the renderer draws in CSS
  pixels. If the camera's scale is defined in **physical pixels** (resize the canvas
  backing store to `cssSize × DPR` on DPR changes, keep world-per-physical-pixel
  constant), the map doesn't visibly zoom while the UI does.
- **Directly blockable, over the canvas only:** Ctrl+wheel and trackpad pinch (a
  `wheel` event with `ctrlKey`, `preventDefault` with a non-passive listener), and touch
  pinch (`touch-action: none`). These drive canvas zoom instead.
- **Not worth blocking:** Ctrl +/−/0 key presses can mostly be intercepted, but that
  would stop the UI from zooming too, and the browser's menu zoom and per-site zoom
  memory can't be blocked anyway.
- **Caveat:** moving the window to a monitor with a different scaling factor also changes
  DPR, and it can't be reliably told apart from browser zoom. With the candidate approach
  the map keeps its physical-pixel size, so it looks smaller on a higher-scaled monitor
  until the user zooms or presses "Fit map". Needs testing on a mixed-DPI setup.
- The renderer interface (`resize(width, height, pixelRatio)` in ARCHITECTURE.md §10.3)
  already receives what any of these approaches would need.

---

## 4. Main screen layout (prototype)

First sketch of the in-game screen, from the GM's layout prototype (2026-12-16):

```
┌──────────────────────────────────────────────────────────┬──────────────────┐
│ ┌─────────────┐                                          │       TABS       │
│ │             │                                          ├──────────────────┤
│ │  TO BE      │                                          │                  │
│ │  ADDED      │                                          │                  │
│ │             │              GRID / CANVAS               │    TAB CONTENT   │
│ └─────────────┘                                          │                  │
│ ┌─────────────┐                                          │                  │
│ │  CHAT AND   │                                          │                  │
│ │  ROLLS      │   ┌────────────────────────────────────┐ │                  │
│ │             │   │ TOOLS (selector, rulers, dice, …)  │ │                  │
│ └─────────────┘   └────────────────────────────────────┘ │                  │
└──────────────────────────────────────────────────────────┴──────────────────┘
```

### Requirements

- [ ] **Canvas:** fills everything left of the right sidebar. The left panels and the
      tools bar **float on top of the canvas**, so the map stays visible around them.
- [ ] **Left column, top: initiative tracker.** A floating panel (prototype).
- [ ] **Left column, bottom: chat and rolls.** A floating panel with the chat log, dice
      roll results and the message input (milestone M3 in ARCHITECTURE.md §15).
- [ ] **Tools bar:** floating, at the bottom center of the canvas. It holds the canvas
      tools: selector, rulers/measurement, dice, and later templates, fog tools and
      walls (GM). The available tools depend on the role (GM or player).
- [ ] **Right sidebar:** a fixed column (not floating) with a **tab bar** at the top and
      the selected tab's **content** below it. Tabs:
      1. **Documents:** character sheets, handouts, notes.
      2. **Compendium:** looking up rules (§1).
      3. **Jukebox:** the music player (§2).
      4. **Settings** (gear icon, at the end of the bar): "Disable animations" and Language,
         both saved in this browser. More settings later.
- [ ] **Panel behavior:**
      - Right sidebar: resizable **horizontally only**, collapsible, not movable.
      - Floating panels: resizable **keeping their proportions**, collapsible. They move
        only to adapt the layout to phones, never by dragging.
      - Sizes, collapsed state and the open tab are remembered per browser.
- [ ] **Zoom** (§3.5): browser zoom scales these panels; only canvas zoom scales the map.
- [ ] **Motion setting:** panel open/close animations follow the `motion` setting
      (ARCHITECTURE.md §10.4).

### Design notes

- In the code, each region is its own SolidJS component around one `<canvas>` owned by
  the tabletop renderer. Panels never re-render the canvas (AGENTS.md rules 8 and 9).
- Input over a floating panel must not reach the canvas. Panning or zooming must still
  work over the canvas area visible between panels.

### Status

- [x] Layout shell built at `/vtt-mockup` (no functionality yet): collapse, resize
      and tab switching work; panel contents are placeholders.

### Open questions

- Where do GM-only tools like the scene list (§3.4) live: a fourth tab, or elsewhere?
- Phone/PWA layout (ARCHITECTURE.md §10.5): the floating panels and sidebar won't fit;
  likely the canvas full screen with panels as bottom sheets or full-screen tabs.

---

## Notes to sync with ARCHITECTURE.md later

These requirements answer several of its open questions (§16):

- **Game system:** D&D 5e.
- **Grid types:** square and hex from the start.
- **Audio:** in scope (the jukebox).

When the architecture is next revised, update §16, §8 (layers, jukebox and compendium
entities, per-player current scene), §9 (three fog modes: none / manual / dynamic) and §15
(add compendium and jukebox milestones).
