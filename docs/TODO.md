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

- [ ] Import the **5etools JSON** data format (see "5etools JSON format" below). It is
      the preferred importer after the viability study of 2026-12-17: much more
      structured than FightClub XML.
  - [x] Phase 1 conversion to SQLite (2026-12-17): monsters (with `_copy` and
        templates), spells (with class lists), conditions, diseases and statuses.
        `crates/compendium` reads the data, `crates/server/src/compendium/` stores it,
        and `leiqvtt compendium import <folder|zip>` runs it (see "Status" below).
  - [x] Phases 2–3 conversion (2026-12-19): every kind of game content in the folder
        (see "Status, all kinds" below). Phase 1 had silently skipped everything but
        monsters, spells and conditions; imports now report every unused file.
- **FightClub5eXML** (reference: <https://github.com/vidalvanbergen/FightClub5eXML>):
  **documented, not implemented.** Its format notes below are kept so an importer can be
  added later without re-research; it is not on the roadmap.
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
- [x] Handle errors well: a file with bad entries imports what it can and reports
      each skipped entry with a reason (file and `name|source`; JSON has no useful line
      numbers once parsed).

### Reference format notes (FightClub5eXML, kept for the future)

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

### 5etools JSON format (viability study, 2026-12-17)

Studied from a local copy of 5etools (v2.42.0). Only `data/` matters; the rest is their
website. leiqvtt contains only the code that reads this format, never the data.

**Contents of `data/`** (123 MB in total):

| Category | Entries | Size |
|---|---|---|
| Monsters (`bestiary/bestiary-<source>.json`) | 4,692 | 12 MB |
| Spells (`spells/spells-<source>.json`) | 1,038 | 1.7 MB |
| Items (`items.json`, plus 230 base items and 230 magic variants) | 2,608 | 3 MB |
| Classes / subclasses (`class/class-<name>.json`) | 43 / 367 | 2.3 MB |
| Species, feats, backgrounds, conditions | 177 / 317 / 175 / 30 | ~2 MB |
| Full book and adventure text (`book/`, `adventure/`) | | 76 MB |

**Why it is a better source than FightClub XML:**

- Structured fields instead of free text: `ac` is `{ "ac": 15, "from": [...] }`, `hp`
  is `{ "average": 7, "formula": "2d6" }`, `speed` is `{ "walk": 30, "fly": 60 }`;
  spells have structured time, range, components and duration; many entries carry
  ready-made tags (`damageInflict`, `savingThrow`, `areaTags`, `senseTags`, …).
- **Stable identity:** every entry is `name|source` (for example `Fireball|XPHB`), so a
  re-import never breaks tokens linked to entries.
- Links and rolls are inline tags: `{@spell fireball|XPHB}`, `{@damage 8d6}`,
  `{@hit 4}`, `{@condition prone}`. They become clickable links and dice rolls.
- Both 2014 and 2024 rules (`PHB`/`XPHB`, `MM`/`XMM`), with `reprintedAs` links.
- Feeds other features: senses → token vision (§3.2), size → token size (§3.1), area
  tags + range → spell templates.
- Official JSON schemas exist in the `5etools-utils` npm package (MIT): useful for
  validation and tests.
- **Homebrew uses the same format**, with a `_meta` block for sources and dependencies.
  The studied copy already mixes homebrew into `data/` (World of Warcraft classes under
  source `WoW`), so the importer treats every source alike and the GM picks which to
  enable.

**Hard parts:**

1. **Inheritance (`_copy` + `_mod`):** 1,146 monsters (24%) are defined as "copy X from
   source Y, then replace/append/insert/remove these parts". Needs a small engine that
   resolves them at import time. The biggest piece of work.
2. **Inline tags:** 117 distinct tags; about 35 cover nearly all uses. Parse them in Rust
   at import time into our own rich-text structure; unknown tags fall back to plain text.
3. **Nested text documents:** `entries`, `list`, `table`, `inset`, `section`, `quote`, …
   About 15 types cover almost everything; clients need one renderer for them.
4. **Data spread across files:** spell class lists live in
   `generated/gendata-spell-source-lookup.json`; magic items like "+1 Longsword" are
   generated from `magicvariants.json` × `items-base.json`; lore and images are in
   `fluff-*.json`; class features are referenced by text IDs.
5. **Fields with several shapes** (`type`, `ac`, `cr`, speeds): one serde model per case.
6. **No images:** `hasToken: true` points to art hosted elsewhere; token art needs
   another source.
7. **The format evolves:** pin to a schema version and keep unknown fields as raw JSON.

**Phases:**

1. Monsters (with `_copy`), spells, conditions; tag parser and text renderer. Enough
   for stat blocks, spell cards and dragging monsters onto the map.
   **Import and storage done** (2026-12-17); the tags are only stripped to plain text
   for search so far. Rendering them as links and rolls, and the stat block / spell
   card UI, are still to do.
2. Items, including generated magic variants.
3. Classes, species, feats, backgrounds (for character sheets).
4. Later: reading full books and adventures in the VTT.

### Import pipeline

**Upload: a ZIP is required.**

- [ ] The GM uploads a **ZIP** of the 5etools `data/` folder (or of the whole 5etools
      folder; only `data/**/*.json` is read). ZIP is required for reliability: one file
      instead of ~600, and it is easy to make on any OS ("Compress to ZIP" on Windows).
      Compressed (deflate) and "store only" ZIPs are both accepted.
- [ ] Later option: the web app builds the ZIP itself from a folder the GM picks, after
      the GM chooses which sources to import (from `books.json`, `adventures.json` and
      each folder's `index.json`), so only those are uploaded.
- [ ] Worst case (every rule, book and adventure): 123 MB raw, **~26 MB** as a
      compressed ZIP. Compression only matters for the transfer (≈10 s vs ≈50 s at
      20 Mbit/s upload); nothing is stored compressed or as files afterwards.
- [ ] A dedicated import endpoint with its own size limit (not the 50 MB asset limit).
- [ ] **Chunked, resumable upload**, so a dropped connection doesn't restart from zero.
- [x] Reading on the server straight from the ZIP (no unpacking to disk), only the JSON
      files it needs, with caps: 64 MiB per file and 1 GiB in total, counted on the
      bytes actually read (protection against "zip bombs"). The data folder is found
      anywhere in the ZIP by its `books.json`.
- [x] For servers on the GM's own machine: import from a folder instead of uploading.
      Done as a CLI command for now (`leiqvtt compendium import <folder|zip>`); an
      environment variable for the web UI can follow.

**Import:**

- [ ] Runs in the background with progress in the UI ("Importing MM… 450 monsters").
- [x] Each source (MM, PHB, …) is imported in **its own database transaction**: it
      either fully succeeds or leaves no trace, and errors are reported per entry.
      Re-importing a source replaces its entries.
- [x] For every entry the database keeps our converted form (searchable columns; the
      resolved entry as JSONB) **and the entry's original JSON** when they differ, that
      is for entries built with `_copy`. For all other entries the stored entry *is* the
      original. Keeping it lets the server re-process everything when the importer
      improves, without a new upload. (Parsed rich text and links come with the tag
      renderer.)
- [ ] Whatever the importer uses from outside the entries is stored too, so the original
      folder is never needed again. Done for spell class lists; fluff (lore and images)
      and legendary groups (lair actions) are not imported yet.
- [ ] **The uploaded ZIP is deleted after the import**, on success and on failure.
      Backing up the data directory backs up the whole compendium.
- [ ] Updating to a newer 5etools version means uploading the new version; stable
      `name|source` IDs keep linked tokens working.
- [ ] Expected database size with everything imported: roughly 150–250 MB (text is
      stored uncompressed, plus the search index). An estimate. **Measured for phase 1**
      on the 5etools 2.42.0 folder: 5,794 entries from 118 sources (4,692 monsters, all
      1,146 copies resolved, 1,038 spells, 64 conditions/diseases/statuses) in a
      **~20 MB** database, imported in about 6 s (release build).

**Storage and transfer formats (decided against alternatives):**

- Binary JSON (MessagePack, CBOR, BSON) was measured: 81% of the bytes are text, so it
  saves only ~11% before compression and is slightly *larger* after it. Protobuf needs a
  fixed schema that this polymorphic data doesn't fit, and would mean converting to our
  own model first anyway. Neither is used.
- Clients never download the whole compendium: they search and fetch single entries
  through the API, as JSON with HTTP compression.

**Compendium pack (our own portable format):**

- [ ] The server can export what it imported as a **compendium pack**: our normalized
      model plus source metadata, compressed with zstd. Used to move a compendium to
      another server, back it up, or share homebrew. Import formats (5etools JSON, and
      FightClub XML if it is ever added) are only ways *in*; the pack is leiqvtt's own
      format.

### Status, all kinds (2026-12-19)

- **What is read:** monsters, spells, conditions/diseases/statuses; **items** (mundane
  base items, named magic items, item groups, and the specific items generated from
  generic magic variants, a port of 5etools' `_createSpecificVariants`: "+1 Weapon" ×
  "Longsword" = "+1 Longsword"), item properties, types and weapon masteries; **classes,
  subclasses, class features and subclass features** (`class/index.json`); **races** with
  subraces merged in like 5etools shows them ("Elf (High)", plus the parent race);
  backgrounds, feats, optional features (invocations, maneuvers…), character creation
  options, actions, skills, senses, languages and scripts, variant rules, deities, cults,
  boons, rewards, psionics, objects, traps, hazards, vehicles and upgrades, recipes,
  decks and cards, tables, bastion facilities, legendary groups (lair actions), random
  encounter and name tables, craft patterns.
- **Keys** stay `name|source`, except where names repeat within a kind: class features
  `name|class|class source|level|source`, subclass features add `subclass|subclass
  source`, subclasses `short name|class|class source|source`, cards add the deck, deities
  the pantheon.
- **Detail tables** (`migrations/0008_compendium_more_kinds.sql`): `compendium_item`
  (type, rarity, price in cp, weight, attunement, weapon/armor, base item and generic
  variant keys) and `compendium_class_ref` (class, subclass and level of subclasses and
  features). Everything else is in `compendium_entry.data`.
- **Skipped files are reported** (`Catalog::skipped`, the import job's `skipped_files` and
  `unrecognized_files`, and the server log): lore (`fluff-*`), other VTTs' automation
  (`foundry*`), book and adventure text, 5etools site tools. A file the importer doesn't
  recognize at all is also a warning.
- **Measured on 5etools v2.42.0** (whole `data/` folder): 19,534 entries from 144 sources,
  0 warnings, 0 unrecognized files; 354 files skipped (149 lore, 11 automation, 173 book
  text, 21 site tools). All 690 class features and 1,564 subclass features import.
- **Built at import time (2026-12-19):** what 5etools builds while showing a page is built
  once, when importing, so search, links and sheets find it like any other entry:
  - **Variants (`_versions`)** become entries of their own, for every kind: "Magic
    Initiate; Cleric", the Aasimar options, monster forms (including variant blocks marked
    `_version`, and legendary group versions from `legendaryGroupTemplate`). The parent
    lists them in `versionNames` and links back through `versionOf`.
  - **Book tables** (`generated/gendata-tables.json`) and **book variant rules**
    (`generated/gendata-variantrules.json`) are imported as `table` and `variant_rule`.
  - **Shared item text** (`itemEntry` in `items-base.json`) replaces each
    `{#itemEntry …}` line, with `{{item.…}}` filled from the item (Ring of Resistance).
  - After this, every `{@…}` link in the imported text resolves except one escaped-quote
    creature name and two book-only variant rule names.
- **Incremental re-import:** each source stores a SHA-256 of its converted content
  (`compendium_source.content_hash`, migration 0009). A re-import still reads the upload
  (~25 s for everything) but writes only sources whose content changed; the job reports
  `sources_unchanged`. A server update that changes how content converts changes the hash,
  so those sources are rewritten on the next import.
- **Measured on 5etools v2.42.0:** 22,536 entries from 153 sources (19,534 before), 0 warnings; 516 of them are versions (368 monster, 118 race, 21 legendary group, 9 feat). A second
  import of the same folder writes 0 entries (153 sources unchanged, 2 s of storing).
- **Not yet:** lore (fluff), full book text, and any **automation** of features
  (only data; rules in code come with sheets).

### Compendium visibility (decided and built, 2026-12-20)

leiqvtt focuses on plain D&D 5e. What each person sees in a game's compendium:

- **Edition:** by default only content usable with the game's rules edition. A 2014 game
  hides sources published since the 2024 Player's Handbook (2024-09-17); a 2024 game hides
  the 2014 books the 2024 ones replaced (PHB, DMG, MM, Screen, EEPC, VGM, MTF). Books that
  work with both (Xanathar's, Tasha's, adventures, undated homebrew) show in either. An
  entry's own `edition` field (`classic` / `one`) wins over its source's.
- **"Show all editions"** (Settings, everyone, off by default) only changes the person's
  own compendium; it's saved in their browser. The GM's **"Show all editions to
  everyone"** (Settings → Compêndio, off by default) turns it on for the whole game.
- **Unearthed Arcana** (`UA…`/`XUA…` sources) and **other franchises** (Universes Beyond:
  World of Warcraft, Icecrown Citadel, the WoW screen) each have a GM switch in Settings →
  Compêndio, off by default, applying to every player. Once switched on they show in
  any edition: turning them on is asking for them.
- **Monsters** (and legendary groups) are for the GM; the GM can let players see them
  (Settings → Jogadores, off by default). Hidden content is neither listed nor readable,
  on the server.
- The lists follow 5etools' own `SourceUtil` (`crates/compendium/src/visibility.rs`).

**Built:** `GET /api/v1/campaigns/{id}/compendium` (search or list by name, kind filter,
pages of up to 100) and `GET /api/v1/campaigns/{id}/compendium/{kind}/{key}`, for the
admin and the game's players; four new game settings (migration 0010); the Compendium tab
(search, kind filter, entry reader with clickable `{@…}` links and a Back stack).
An `{@item …}` link may name a group of items ("Holy Symbol") or a generic magic item
("+1 Weapon"), which are kinds of their own: asked for an `item` that doesn't exist, the
server answers the `item_group` or `magic_variant` of that key. A group lists its items.

**Middle-click scrolling** is done by the app on Windows Chromium
(`web/apps/vtt/src/autoscroll.ts`): with the page zoomed, the browser's own looks in the
wrong place and scrolls nothing, or another panel (seen in Chromium 159, also on a plain page).

**Not yet:** sheets reading the compendium (adding an entry to a sheet), item and spell
detail headers (level, school, rarity…) above the text, images.

### Shared class features (decided and built, 2026-12-20)

5etools stores a class feature once per class and level, so the PHB alone had 63 "Ability
Score Improvement" entries. The importer now stores one **shared entry per level** for
features that are the same rule for several classes: the level 4 ASI, the level 8 ASI, …,
each with its own wording ("When you reach 8th level…"), and the level 6 ASI only the
Fighter has stays the Fighter's. Sheets can then assign exactly the right one on level-up.
- Members must have the same kind, name, level and rules edition (2014 or 2024), and the
  same text once class-only parts are set aside: the 2024 books' "You gain this feature
  again at Barbarian levels …" sentence, a "4th-level artificer feature" label line, links
  to 5etools pages, free-rules flags and `otherSources`.
- Books can share within an edition: Tasha's Artificer gains the PHB's ASIs and Eberron's
  2024 Artificer the XPHB's (the entry lives in the book most members are from). The PHB
  and XPHB ASIs are different rules and stay apart; so do the TCE sidekicks' own ASIs,
  which are worded for sidekicks.
- The shared entry belongs to every (class, level) pair (`compendium_class_ref` has several
  rows) and answers to the members' old per-class, per-level keys
  (`compendium_entry_alias`; the latest import wins), so class pages, `{@classFeature}`
  links and future sheets that name a feature by class and level keep working. A class's
  features always come with its page, whatever book they're stored in.
- The reader shows "Obtida em: Bard, Fighter, …" (each class linked) below the text; lists
  show each feature's level.
- Result on the full 5etools data: class features 690 → 570; each PHB ASI level is one
  entry shared by 13 classes.
- [ ] Phase 3: subclasses stored once per class edition (Aberrant Mind for the 2014 and the
      2024 Sorcerer, each with its intro feature) show as duplicate lines.

### Automation decisions (2026-12-20)

Answers to the open questions about automating sheets; the rest kept their proposed
defaults.

- **What first:** conditions, then the 2014 PHB classes and subclasses, feats, races and
  SRD items.
- **Hand-written rules** live in the repo, one per entry keyed by `name|source`, holding
  only mechanics, never book text. The `foundry-*.json` files are a source too; a
  hand-written rule wins.
- **Situational effects** (War Caster on concentration saves, advantage against being
  frightened) show a reminder on the roll with a one-click "roll with advantage", never
  applied silently. Each reminder can be turned off on the sheet ("Disable War Caster
  reminder"), off by default.
- **Concentration** is its own roll, offered when a concentrating character takes damage
  (DC 10 or half the damage); War Caster applies there automatically.
- **Toggled features** (Rage) are on/off switches on the sheet that apply their effects
  and count uses.
- **Features nobody automated** just show their text: no "not automated" badge.
- **Magic item prices:** the data's value when present, else the rarity; never a guess.

### Status (phase 1, 2026-12-17)

- **`crates/compendium`** (pure, no I/O): `fivetools::load(&dyn DataFiles)` returns a
  `Catalog` of sources, entries and warnings. It finds files through the folder's own
  `index.json` files, so homebrew listed there imports too.
- **`_copy` resolution** is a port of 5etools' `copyApplier` (their code is MIT): property
  inheritance with `_preserve`, monster templates (`_templates`, `_root` + `_mod`),
  `<$variable$>` text (`name`, `short_name`, `to_hit__str`, `damage_avg__…`, …) and the
  modification modes the data uses: `replaceTxt`, `prependArr`, `appendArr`,
  `appendIfNotExistsArr`, `replaceArr`, `replaceOrAppendArr`, `insertArr`, `removeArr`,
  `remove`, `setProp`, `appendStr`, `prefixSuffixStringProp`, `scalarAddProp`,
  `scalarMultProp`, `scalarAddHit`, `scalarAddDc`, `addSenses`, `addSkills`, `addSaves`,
  `addSpells`, `replaceSpells`, `removeSpells`, `maxSize`, `scalarMultXp`. An unknown
  mode skips that entry with a warning. `renameArr` was added for versions (2026-12-19).
  Not ported (unused by the data): `calculateProp`, `addAllSaves`, `addAllSkills`,
  `replaceName`.
- **SQLite** (`migrations/0002_compendium.sql`): `compendium_source`, `compendium_entry`
  (kind, source, name, stable `key`, `data` and `original` as JSONB),
  `compendium_monster` (CR, size, type, AC, HP, speed, vision ranges, …),
  `compendium_spell` and `compendium_spell_class`, and a contentless FTS5 index
  (`compendium_entry_fts`, names ranked above text, accents ignored).
- **CLI:** `leiqvtt compendium import <folder|zip> [--source CODE]…`, `list`,
  `search <text>`, `remove <CODE>`.
- **Upload API** (`/api/v1/compendium`, flow documented in
  `crates/protocol/src/compendium.rs`):
  - `POST /uploads` → `PUT /uploads/{id}?offset=N` (raw chunks, at most 8 MiB, offset
    must match `received_bytes`) → `POST /uploads/{id}/import` (202, background job) →
    poll `GET /imports/{job_id}`. `GET`/`DELETE /uploads/{id}` resume or cancel.
  - `GET /sources`, `DELETE /sources/{id}`.
  - Limits: 1 GiB per upload, 4 unfinished uploads, one import at a time
    (`import_in_progress`). Error codes: `invalid_file_name`, `upload_too_large`,
    `too_many_uploads`, `chunk_too_large`, `chunk_past_end`, `upload_offset_mismatch`,
    `upload_incomplete`, `invalid_zip`, `not_5etools`, `upload_not_found`,
    `import_not_found`, `source_not_found`.
  - Uploads live in `<data dir>/uploads` and are deleted when the import ends (success
    or failure), on cancel, and at startup. Upload and job progress is in memory only.
  - The web import form uses it (SDK `uploadFile()` retries and resumes chunks).
    Measured: the whole `data/` ZIP (27 MB) uploads in ~0.2 s on localhost and imports
    in ~5 s.
  - **No authentication yet** (M1): anyone who can reach the server can import or
    remove content.

### Design notes

- [x] Parse files in a new pure Rust crate, `crates/compendium`. Each importer (5etools
      JSON now; possibly FightClub XML later) reads its format into one
      **format-independent internal model** (`Monster`, `Spell`, `Item`, …). No input
      format is the storage format.
- [ ] Keep the **original raw text** of each entry next to the parsed fields, so
      nothing is lost when our model doesn't cover a field yet.
- [x] Store entries in SQLite, tagged with their source, and use FTS5 for search.
- [ ] Imports run on the server (the GM uploads the file through `/api/v1`). Players
      get entries through the normal API, so hidden-information rules apply
      (for example, players don't see monster stat blocks unless the GM shares them).
- [ ] Start with compiled compendium files only. Importing raw `Sources/` and
      `Collections/` (resolving XInclude) is a possible later feature.
- [ ] Parse inline references such as rolls, attacks and spell names into structured
      links where we can.

### Content and licensing

- [ ] **leiqvtt does not ship non-SRD content.** Users import files they have the
      right to use. The MIT licenses of the FightClub5eXML repository and of 5etools
      cover their code and tooling, not the D&D book content in them.
- [ ] Shipping or offering an SRD-only compendium by default is possible but
      optional; its license terms need checking first.

### Open questions

- ~~Our own long-term file format~~: the compendium pack (see "Import pipeline").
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
- [ ] Grid settings: color and opacity (done, in the Scenes panel), and the distance per
      cell, for example 5 ft (with the ruler). There is no cell size: positions are measured
      in cells, and map images are resized to fit them (ARCHITECTURE.md D-22).
- [x] **Lining up a map image with the grid** (decided 2026-12-26): the GM moves and
      resizes the image, and its **corners snap to grid junctions**. While dragged it
      follows the pointer freely and snaps to the closest fit when released; holding Alt shows
      that fit during the drag, and Alt+Shift places it freely, off the grid (changed
      2026-12-28). On hex grids there is no corner snapping: it is always free. A scene can hold
      **several images**.
  - Resizing keeps the proportions, and snaps to the closest fit; Shift stretches freely.
  - An image from the library is placed at 70 pixels per cell, in whole cells. One dropped
    from a document (its row, or the picture in its window) always fits in **one cell**, on the
    Tokens layer.
- [ ] **Distance unit follows the game data, not the GUI language** (ARCHITECTURE.md
      D-15).
      - [ ] Detect the unit from the campaign's compendium data on import (speeds,
            senses and ranges: `"walk": 30`, `darkvision 60 ft.`, spell ranges with
            `"type": "feet"`). 5etools data uses feet, so a pt-BR campaign using it
            still measures in feet (5 ft per square).
      - [ ] The campaign stores that unit (`ft` or `m`) with a default distance per
            cell (5 ft or 1.5 m). New scenes inherit it, and the GM can override it
            per campaign or per scene.
      - [ ] Values are never converted: measurements, ranges, vision and templates
            use the same unit as the data they come from.
      - [ ] Compendiums with different units in one campaign (decided 2026-12-26): do
            nothing for now; each source shows the unit it has. Needs playtesting (§3.8).
- [ ] **Tokens snap to the grid automatically when you drop them.**
      - [ ] Square grid: snap to the cell center. Large creatures (2×2, 3×3, …) snap
            to the cell corners, so the token covers whole cells.
      - [ ] Hex grid: snap to hex centers (using axial/cube coordinates).
      - [ ] While dragged, a token follows the pointer freely; holding Alt shows
            where it would snap. Alt+Shift places it off the grid (changed 2026-12-28).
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

- [ ] Visibility is calculated from walls (doors: §3.6, windows) and each token's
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
- [x] The GM can **move players between scenes**. This changes which scene a player
      is *viewing*. It does not move their tokens.
  - [x] Move everyone at once ("party view"), or move individual players (to split
        the party).
  - [x] The GM can view any scene without moving players ("preview / prep" mode).
- [ ] When moved, a player's client switches to the new scene: it receives a new
      snapshot and the old scene's data is unloaded.
- [x] The GM can mark a scene as **public**. Players can open public scenes themselves
      (decided 2026-12-26); any other scene only when the GM moves them there.
- [x] **A scene is read-only for players while the GM isn't in it** (decided 2026-12-26):
      no new tokens, no movement, nothing that changes the server's state. What happens only
      in their own browser (zoom, pan, hover effects) still works. The server enforces it.
  - "In it" means the GM is connected and viewing that scene, so previewing another scene
    also pauses the one the party is in.
- [ ] While the GM is in the scene, **players may place tokens** of the documents assigned to
      them, and no others (decided 2026-12-26).
- [x] Scene list management for the GM: create, duplicate, rename, reorder, delete. Placing
      map images comes with step 4 (§3.9).
- [x] The server tracks each player's current scene, and only sends a player events
      for the scene they're viewing, plus campaign-wide streams (chat, dice, jukebox).

**Built in step 2** (2026-12-26; protocol `scene` module, `crates/server/src/scenes.rs`):

- Moving everyone also takes the GM along, and brings back whoever was apart or browsing a
  public scene. A new scene is private and moves nobody.
- A player always sees the name of the scene the GM put them in, public or not. No other
  private scene is ever sent to them.
- Each player's client gets events only for the scene they view, numbered per scene. A
  connection that falls behind is closed and reconnects with a fresh snapshot.
- A deleted scene stays in the database, hidden, while it can be undone (§3.7), so undo brings
  back everything in it and whoever was there. Then it is erased.
- "The scene is read-only" is computed and shown to players, but there is nothing to refuse
  yet: the token commands of step 5 must check it on the server.

### 3.5 Canvas zoom

- [x] The canvas has its **own zoom** (mouse wheel, pinch, keyboard shortcuts, a zoom
      slider and "fit map" / "100%" buttons).
- [x] Pinch **over the canvas** goes to canvas zoom. Browsers report a trackpad pinch as
      Ctrl+wheel, so both are captured there (`preventDefault` on `wheel` with `ctrlKey`,
      and `touch-action: none` on the canvas).
- **Built in step 3** (2026-12-26): dragging with the middle or right button, or one finger,
  moves the map. The left button does too, except with the **select tool**: there it draws a
  selection box, as in image programs (decided 2026-12-26).
  - The box selects the tokens it touches (2026-12-27). A map image has to be whole inside it,
    or every box would catch the map; a locked image is never caught. Shift adds to the
    selection, with the box or a click. What is selected moves, is reordered, locked and
    deleted together, in one step to undo.
  - Those actions are in a **menu that opens with a right click** on an image (decided
    2026-12-28), which selects it first if needed. Dragging with the right button still moves
    the map. Still to do: a way to open it on touch screens.
  - The wheel or a pinch zooms where the pointer is, from 15% to 500%. 15% is the farthest
    (decided 2026-12-26): a square is always one cell, and cells are still easy to tell apart.
  - With the map focused: arrows move, + and - zoom, 0 fits, 1 is 100%, Escape drops the box.
  - Each scene keeps its view until the page closes.
- **Browser zoom scales the canvas too, like the rest of the page** (decided 2026-12-26).
  Browsers offer no way to exclude one element and Roll20 doesn't solve it either, so we
  don't try for now.

### 3.6 Moving tokens, walls and doors (decided 2026-12-26)

- [ ] **Who moves what:** the GM moves every token. A player moves the tokens of the
      documents assigned to them (§8): their character, plus anything else the GM assigns
      to them, such as a summoned creature.
  - [x] The GM **assigns a document to a player** from its Overview ("Belongs to"), or takes
        it back (`POST …/documents/{id}/assign`).
  - Assigning also lets the player see and edit the sheet, like any owner, so they can
    track a summon's HP.
- [ ] **Only the drop is shared.** Nobody else sees a token while it is being dragged. When
      it is dropped, it lands in place for whoever moved it, and **slides** to its new
      position for everyone else (it jumps when `motion` is off).
- [ ] **A move carries the path that was dragged,** not just the destination. Others see the
      token slide along that path.
- [ ] **Walls block movement** for players, never for the GM. The server checks the dragged
      path against them (AGENTS.md rule 3).
- [ ] **Doors** are walls that can let tokens through. The GM sets each one **locked** or
      **unlocked**; there is no separate open/closed state. Unlocked, it blocks neither
      player-controlled tokens nor sight (as far as the token's vision reaches). Locked, it
      blocks both, like a wall. Good enough for the first version of doors; to be
      playtested.

### 3.7 Undo (decided 2026-12-26)

- [ ] Most GM edits can be undone. **Built from the first version,** together with the first
      edits. When building it, ask about any action that can't be undone cleanly.
- [ ] **Everyone undoes only their own actions,** the GM included. Each person has their own
      history: the last 50 actions per scene, forgotten when the server restarts. For now the
      GM has no automatic way to undo a player's action.
- [ ] An undo is refused, with a message, when someone else has changed the same thing since.

**Built so far:** the GM's changes to the scene list (create, duplicate, rename, publish,
reorder, delete), 50 per game, with Ctrl+Z while the Scenes panel is open. Moving players and
opening scenes aren't undoable: they change where people are, not a scene. Inside each scene
(step 4b), a separate history covers its images and grid, with Ctrl+Z anywhere in the game
except text fields and windows. While the Scenes panel is open, only on the map itself and on
the panel's grid fields. Still to do: tokens (step 5).

- **Undo has no button** (decided 2026-12-27), except after **deleting a scene**: the Scenes
  panel then offers one for 15 seconds (`UNDO_SCENE_TTL` in the server). Its border shows the
  time left in red, running out counterclockwise at the same speed on every side. Names over 25
  characters are trimmed there. When the time runs out the server **erases the scene for good**
  (decided 2026-12-27): its rows, its undo history and every step about it. The steps before
  the deletion go too, so a late Ctrl+Z does nothing.
- Undoing "create scene" is refused once the scene has images (`undo_scene_in_use`); deleting
  the scene still works, and can be undone. An untouched copy can be undone with its images.
- **What it costs** (measured 2026-12-27, release build): a full history of 50 changes takes
  about 31 KB of memory per scene and GM, until the server restarts. Remembering a change takes
  under 1 µs. An undo costs the same as any edit: about 1 ms of processor time, plus the disk.
  Changing several images at once is one change, but takes about 0.6 KB for each image.

### 3.8 Waiting for playtesting

Each of these keeps its simple default, even if it looks broken, until a later phase:

- Phone layout of the canvas.
- Compendiums with different distance units in one campaign.

### 3.9 First version

**Scope** (decided 2026-12-26): scenes, map images, square grid and live tokens. Walls and
doors, fog, and hex grids come later.

**Build order** (agreed 2026-12-26). Each step is usable and tested on its own:

1. [x] **Assign documents:** the GM picks which player a document belongs to, or takes it
       back. Live for everyone.
2. [x] **Scenes:** create, rename, reorder, duplicate, delete, mark public, move players
       (all or some). Toolbar split into two sections, with the Scenes panel. Live sync per
       scene (sequence number, fresh snapshot after a gap), the read-only rule, and undo.
3. [x] **Renderer:** `web/packages/tabletop` (PixiJS) replaces the placeholder: square grid,
       pan, zoom, fit. Grid math in `crates/geometry`, used in the browser through WASM; this
       adds the wasm32 build to `just`, CI and the Dockerfile.
4. [ ] **Assets and map images** (rules in §9), in three parts:
   - [x] **4a. Library:** the Assets tab, GM uploads, the new limits, and document uploads that
         name their document.
   - [x] **4b. Map images:** place from the library or by dropping a file, move, resize with
         corner snapping, reorder, lock, delete, undo; grid color and opacity. Players may load
         an image only while they can view a scene that uses it.
   - [ ] **4c. Players' uploads:** pending approval, expiry and limits.
5. [ ] **Tokens:** drag a character or NPC from Documents onto the map, move with snapping,
       select several with the selection box,
       slide for the others, resize, hide, delete. Linked/instance rule from §6. The move
       already carries its path, so walls need no protocol change.

**Left out on purpose:** ruler, HP bars on tokens, monsters dragged straight from the
compendium, drawing, pings.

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
  - [x] **Two sections with a divider** (decided 2026-12-26; only Scenes is there so far): general tools on the left
        (selector, rulers, dice), GM tools on the right (scenes, fog of war, layers). Only
        the GM sees the GM section, except **Scenes**, which players also get, to open
        public scenes (§3.4).
  - [x] **Dice roller** (the Dice tool): a panel rises from the bar, everything centered.
        Top to bottom: quick rolls (d4, d6, d8, d10, d12, d20, d100; one die, no
        modifier), a custom roll (number of dice and modifier with − / + steppers, die
        type), who sees it (public / GM / hidden), and the result: each die + modifier,
        then the total. **The modifier is added to each die** ((d6 + 2) + (d6 + 2)).
        The server rolls (`POST /api/v1/campaigns/{id}/rolls`). Choices are remembered
        per browser; Esc closes the panel. Outside a game (the layout mockup) it uses `POST /api/v1/rolls`.
  - [ ] Send rolls to the table: store them, put them in the chat log and broadcast them
        by visibility (M3). Until then only the roller sees a roll, whatever the setting.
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
- [ ] **Zoom** (§3.5): canvas zoom scales only the map; browser zoom scales everything.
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

- Phone/PWA layout (ARCHITECTURE.md §10.5): the floating panels and sidebar won't fit;
  likely the canvas full screen with panels as bottom sheets or full-screen tabs. Left
  for a later phase (§3.8).

---

## 5. GUI user flow (prototype)

The pages and how a user moves between them. Sign-in is still a **mock** saved in the
browser (`web/apps/vtt/src/mock/`) until accounts exist (M1). Games and imported content
are real: they come from the campaigns API (`/api/v1/campaigns`) and the compendium API
(§1).

| Path | Page | Notes |
|---|---|---|
| `/auth` | Sign-in (username + password) | The first screen. Mock: hard-coded `dev` / `dev`, checked in the browser, no hashing. Shows the server status and the language picker. |
| `/first-steps` | Content import | Shown right after sign-in **only while no content is imported**; otherwise sign-in goes to `/games`. "Skip for now" goes to `/games`. |
| `/games` | Games (tables): create, edit, delete, open; imported content; import option | Import opens the same import form in a dialog. Sign out in the top bar. |
| `/vtt/{game_id}` | The in-game screen (§4) for one game | `game_id` is a random UUIDv7 made when the game is created. Unknown ids show "Game not found". The sidebar footer links back to `/games`. |
| `/vtt-mockup` | The same screen without a game | Kept for layout work; `?role=player` works on both in-game paths. |

**Rules (in `src/router.ts`):**

- [x] Signed out: every path goes to `/auth`. After sign-in, the user returns to the page
      they originally opened (for example a `/vtt/{id}` link), otherwise to `/` → first page.
- [x] `/` and `/auth` while signed in go to `/first-steps` (no content) or `/games`.
- [x] `/first-steps` redirects to `/games` once content exists.
- [x] Real content import and content list (§1 Import pipeline, upload API).
- [x] Games stored on the server (`/api/v1/campaigns`: list, create, read, update,
      delete). Each game has a name, a description, a rules edition (`2014` by default,
      or `2024`) and a distance unit (`feet` by default, or `meters`). No owner or access
      control until M1.
- [ ] Replace the sign-in mock in M1: real sign-in (invite + password, bearer token).
- [ ] Who sees what: only the GM should create games and import content; players see the
      games they were invited to. Not modeled yet (the mock user is always a GM).

---

## 6. Sheets (backend plan, 2026-12-17)

Character sheets (players) and NPC sheets (monsters, GM characters). This section plans
the **backend**: data model, rules engine, storage, API. The backend must expose
**structured, actionable data** (click to roll, buttons that spend resources, live bars),
not just text fields, because two different sheet front ends sit on it (below).

### Two sheet front ends, one backend (decided 2026-12-20)

- **Classic sheet (built first):** a Roll20-style digital version of the official WotC
  5e character sheet (the fillable PDF: page 1 stats, combat, attacks and equipment;
  page 2 details and backstory; page 3 spellcasting). Same layout the players already
  know, with most things on one screen, but clickable (roll from any number) and
  automated (derived values fill in, resources count down).
- **Game-style sheet (future, not built yet):** the "videogame-like" sheet planned
  earlier: big action buttons, live bars, resources as icons. Documented so the backend
  and the classic sheet never assume a single layout.
- **The rule that keeps both cheap to maintain:** every game rule lives once, in Rust
  (`crates/dnd5e`), never in a sheet component. Proficiency checks, attack and damage
  lines, AC, carrying capacity, spell DC: one function each (for example
  `dnd5e::proficiency(actor, item)` is the one `checkProficiency()`), and both sheets read
  its result. The server sends the **derived** sheet with the definition and state; a
  front end only lays out values and sends commands ("roll this attack", "spend a slot",
  "equip this item"). Rules needed instantly on the client (before the server answers)
  use the same Rust code through WASM (ARCHITECTURE.md rule 7), not a TypeScript copy.
- **In the web code:** the sheet's data, commands and roll calls live in one shared
  module (a sheet store over the API); `ClassicSheet` and, later, `GameSheet` are only
  views over it. A second sheet is then a UI task, and a native client can build its own
  view on the same API.

Minimum content comes from two references (in the GM's downloads, not in the repo):
the official 2014 WotC character sheet (3 pages) and a 2024 NPC stat block (the Lich,
XMM p.196), which covers attacks, legendary actions, spellcasting, resistances and
immunities. Weaknesses (vulnerabilities) are not on the Lich but are in the data
(`vulnerable`, 146 monsters).

### Class sheets study (2026-12-21; first part built 2026-12-22, CLASS_SHEETS.md §6.8)

From studying the fan-made pt-BR class sheets the GM uses
([CLASS_SHEETS.md](CLASS_SHEETS.md)):

- **Decided:** saves and skills grouped under their governing ability, all blocks
  equally tall; one layout for every class, filled from the compendium's class data;
  abilities open their full text on click and can be shared in the chat (a shared ability
  is readable from the chat by everyone who gets the message, but stays hidden in their
  compendium); the Clérigo is modelled on the Druida.
- **Layout, fixed:** left skills, middle actions, right features. Features never spill into
  the middle column; their column scrolls. CA, HP, initiative and speed go above the
  actions, in a container reserved from the first version. Narrow windows get buttons for
  three modes: actions first (default), skills first, or free scroll in both directions.
- **Features column:** title, action type, origin and level, and a chat icon that posts
  title, origin, level and description. The action
  type isn't a field in the class data; it can be read from the text (2014) and from
  `class/foundry.json` (2024), with hand-written corrections (CLASS_SHEETS.md §6.2.1).
- **Focus (2026-12-22):** showing features and importing them automatically from class,
  subclass and level come first. Everything in a few glances, familiar to WotC sheet
  users, plus what only a VTT can do; trivial things are automated now, the rest step by
  step. Layout, import rules and build order: CLASS_SHEETS.md §6.4–6.7.
- **Race (built 2026-12-23):** race and subrace selection, their skills, and a box with
  armor, weapon, tool and language proficiencies. Rules and what's left: CLASS_SHEETS.md
  §6.9.
- **Class and race tabs (built 2026-12-23):** the features column has a tab for each, and
  racial traits are features. Rules: CLASS_SHEETS.md §6.10.
- **Archived:** an exclusive layout per class, and its feature cards.

### What a sheet must hold (minimum)

**Character (from the WotC sheet):**
- Identity: name, player, species ("race" in 2014), class(es) and level(s), subclass,
  background, alignment, XP.
- Abilities: the six scores, their modifiers, saving throws (proficient or not).
- Skills: the 18 skills, each not proficient / proficient / expertise; passive
  Perception (and, where used, other passives).
- Combat: AC, initiative, speed(s), proficiency bonus, HP maximum / current / temporary,
  hit dice (total and spent, per die size), death saves (3 successes, 3 failures),
  inspiration (2024: Heroic Inspiration).
- Attacks and spellcasting: name, attack bonus, damage and type.
- Proficiencies: armor, weapons, tools, languages.
- Equipment, currency (cp, sp, ep, gp, pp), treasure.
- Features and traits (from species, class, subclass, background, feats).
- Personality: traits, ideals, bonds, flaws.
- Page 2: age, height, weight, eyes, skin, hair, appearance (image), backstory, allies
  and organizations (with a symbol image), additional features.
- Spellcasting (page 3), per spellcasting class: ability, save DC, attack bonus;
  cantrips; spells per level 1–9 with slots total / expended; spells known and which
  are prepared.

**NPC (from the Lich stat block):**
- Name, size, creature type (+ tags, e.g. "Wizard"), alignment.
- AC, initiative (modifier and 2024 passive score, e.g. +17 (27)), HP (average and
  formula), speeds (walk, fly, swim, climb, burrow, hover).
- The six scores with modifier and save.
- Skills, damage resistances, immunities, **vulnerabilities**, condition immunities,
  gear, senses (with passive Perception), languages.
- CR, XP (and XP in lair), proficiency bonus.
- Traits; actions; bonus actions; reactions; legendary actions (uses per round, more in
  lair); mythic actions; lair actions and regional effects (5etools `legendaryGroup`).
- Spellcasting blocks: ability, save DC, attack bonus, spells at will / per day /
  per rest, and how each block is shown (as a trait, action, reaction or legendary
  action).
- Limited uses written in names, e.g. "Legendary Resistance (4/Day, or 5/Day in Lair)".
- Source and page.

### Core idea: one creature model, three layers

PCs and NPCs share **one model** (an *actor*): both have abilities, saves, skills, HP,
AC, defenses, actions and spells, so the UI, dice, tokens and conditions work the same
for both. What differs is where the numbers come from:

1. **Definition** (changes rarely, edited out of combat):
   - **NPC: declared.** The stat block's numbers are taken as given (monster numbers
     often don't follow player formulas, e.g. the Lich's Arcana +19). It is a copy of
     the compendium entry, editable by the GM.
   - **PC: built.** Base ability scores, species, background, class levels, subclass,
     feats, choices made (skills picked, ability increases), inventory, spells known
     and prepared. Most numbers are derived from these.
   - **PC: manual mode.** Every number typed in, like the paper sheet, with the engine
     only deriving modifiers, saves and skills. Works before the builder exists, and for
     homebrew the importer doesn't understand.
2. **Derived** (computed by the rules engine, never the source of truth): modifiers,
   proficiency bonus, saves, skills, passives, initiative, AC, max HP, spell DC and
   attack, spell slots (including the multiclass table), attack and damage lines,
   carrying capacity. **Overrides** (a GM sets AC 22) win over derived values and are
   stored separately, so the UI can show that a value is overridden.
3. **State** (changes constantly during play): current and temporary HP, hit dice spent,
   spell slots spent, death saves, conditions and exhaustion, concentration,
   inspiration, limited-use counters (Legendary Resistance 4/day, legendary actions
   3/round, Action Surge…), currency.

### Rules engine (proposed: new pure crate `crates/dnd5e`)

- Pure Rust, compiles to WASM (AGENTS.md rules 6 and 7): `derive(definition, state,
  modifiers) -> Derived`. The server runs it to answer the API; the web app can run the
  same code through WASM for instant previews while editing.
- 5e-specific code stays out of `crates/model`, which keeps the system-neutral parts
  (actors as containers, commands, events), so another system could be added later.
- **Modifiers** (like Foundry's "active effects"): small structured effects such as
  "+1 AC", "+1 to saves", "resistance: fire", "speed +10", "advantage on Perception".
  They come from items, feats, features and conditions. Where the data is structured,
  they are created automatically (items: `bonusAc`, `bonusSavingThrow`, `bonusWeapon`,
  `resist`; armor: `ac`, `strength`, `stealth`); otherwise the user adds them by hand to
  a feature. This avoids having to parse every feature's text before the sheet is useful.
- **Rollables extracted from tags**, not from prose: `{@hit 12}` (to hit),
  `{@damage 4d12 + 5}` + the damage type after it, `{@dc 20}` + `{@actSave con}`,
  `{@atk mw}` (2014) / `{@atkr m,r}` (2024), `{@dice}`, `{@recharge}`. Measured: 71% of
  monster actions (6,836 of 9,649) carry a to-hit or DC tag. The text is kept for display;
  the extracted parts become buttons.
- **Limited uses** parsed from names and text where possible ("(3/Day)", "(Recharge
  5–6)", "Once you use this feature, you can't do so again until you finish a Long
  Rest") and otherwise added by hand as a counter.
- **Rests:** short and long rest apply the reset rules (HP, hit dice, slots, counters).
- **Both editions in the data:** 2014 (`PHB`, `MM`) and 2024 (`XPHB`, `XMM`) differ
  (ability increases from species vs background, exhaustion, weapon mastery, initiative
  score). Entries carry `edition` (`classic` / `one`).
- **2014 rules first** (decided). The PC builder (phase 4) follows the 2014 PHB:
  ability increases from race, the 2014 exhaustion levels, no weapon mastery. 2024
  content still works where numbers are declared: any monster (including 2024 ones like
  the XMM Lich) as an NPC sheet, and any character in manual mode. 2024 building comes
  later as a campaign setting.
- **Warn, never block** (decided). When a rule says no (no spell slots left, a 0/3
  counter, casting while unable), the engine returns a warning and the action still
  happens. The GM can always override. This keeps homebrew and rulings possible.

### Storage (proposed)

- One table `actors`: `id`, `campaign_id`, `kind` (`pc` / `npc`), `name`,
  `owner_user_id` (null for GM-owned), `compendium_key` (e.g. `monster:lich|xmm`, for
  "update from compendium"), `definition` (JSONB), `overrides` (JSONB), `state` (JSONB),
  `version` (for conflicting edits), timestamps. Replaces `characters` in
  ARCHITECTURE.md §7.1.
- **Self-contained sheets:** compendium data a sheet uses is **copied in** when added
  (the monster's stat block, the species, class features, items, spells). Removing or
  re-importing a source never breaks a sheet, homebrew edits stay local, and a sheet
  can be exported as one JSON file. Cost: rows of tens of kB, which is fine.
- Derived values are not stored (or only cached); they are recomputed from the layers.

### Tokens and sheets

- A token points to an actor. Two modes (Roll20 calls these linked and unlinked):
  - **Linked:** the token shows the actor's state (stored in `actors.state`); damage to
    the token is damage to the sheet. The same linked actor on another scene shows the
    same HP (one Strahd, wherever he appears).
  - **Instance:** tokens share the actor's definition, but each has its own state
    (`tokens.state`: HP, conditions, counters). A fireball on three of four goblins
    changes three tokens; fixing the Goblin's definition fixes all four.
- **Defaults** (decided), adjustable per token within the rule below:
  - PCs: linked.
  - Monsters dragged from the compendium: instances.
  - NPCs the GM creates by hand: linked (usually named characters).
- **One linked token per actor per scene** (decided). The same linked actor may appear
  on several scenes at once and share one state (Strahd in the village and in the
  castle). Within one scene, example: a *clone* spell or a
  mirror image of a PC.
  - Duplicating a linked token works, but **the copy is always an instance**.
  - Trying to link an instance while the actor already has a linked token on that scene
    is **refused with a warning** (`actor_already_linked`). This is a hard rule, unlike
    the rules engine's "warn, never block": it keeps the meaning of "linked" unambiguous.
  - Once the linked token is deleted, an instance may be **promoted** to linked.
  - **An instance is never the source of truth** (decided). It inherits the sheet's
    definition and keeps its own state only while it is an instance. Promoting it takes
    the actor's state; the instance's own state is discarded (the UI says so before
    confirming). Only once linked does the token show the sheet's truth.
- State commands target a **token**; the server writes `actors.state` or `tokens.state`
  depending on the link, so clients don't need to care which.
- **Promote to a new actor** ("this goblin is now Grax the boss"): creates an actor from
  the shared definition plus that token's state, and links the token to it.
- The token's bars and vision come from the sheet: HP bar, size → token size, senses
  (darkvision, truesight…) → vision for dynamic fog (§3.2).

### API and live updates (proposed)

- **REST** for the definition: create a PC, create an NPC from a compendium entry, read,
  list, delete, export / import as JSON, edit the definition (validated).
- **WebSocket commands** for state during play, typed rather than generic patches, so
  the server can validate them and log them in chat ("Lich takes 31 force damage"):
  `actor_damage` / `actor_heal` (with type, so resistances apply), `actor_temp_hp`,
  `actor_condition_add` / `_remove`, `actor_resource_use` / `_restore`,
  `actor_spell_slot_use`, `actor_death_save`, `actor_rest` (`short` / `long`),
  `actor_roll` (check, save, skill, attack, damage, initiative; rolled on the server).
- Payloads include the **derived** values, so simple clients (a future native client,
  a bot) don't need the rules engine.

### Who sees what (projection, ARCHITECTURE.md §5.5)

- The GM sees everything.
- A player sees their own PC in full.
- **NPC sheets: nothing until revealed** (decided). Players see only the token. The GM
  reveals each piece separately: name, HP as a status (unhurt / bloodied / down),
  conditions, and later chosen parts of the stat block. Exact HP numbers are never shown
  to players unless the GM chooses to.
- **Other players' PCs: everything by default** (decided), to encourage cooperation
  rather than hidden agendas. A campaign setting can narrow it later if a table wants.
- The server strips hidden fields; the client never receives them.

### Dependencies

- **Server-side games (campaigns):** done (phase 0, §5).
- **Dice engine (M3):** every roll button needs dice. The parser is done
  (`model::dice`: `NdX`, `d%`, keep/drop, arithmetic, exact and floored averages,
  bounds); rolling on the server and showing rolls in chat come with M3.
- **Live sync (M2):** state commands need the campaign room (WebSocket).
- **Compendium phases 2–3:** the PC builder needs items, classes, subclasses, species,
  backgrounds and feats imported. NPC sheets need only what is imported now, plus
  `legendaryGroup` (lair actions and regional effects, 191 groups in
  `bestiary/legendarygroups.json`), which the importer doesn't read yet.

### Phases (proposed)

0. ~~**Server-side games first**~~ (done): games (create, edit, delete, list) moved from
   the browser mock to the server, before real accounts (M1). Sheets attach to them.
1. ~~**Model and engine**~~ (done): `crates/dnd5e`.
   - `Creature` (the declared definition), `Overrides`, and `derive()`: proficiency
     bonus (from CR), modifiers, all saves and skills (declared or modifier, with the
     proficiency that explains each), passive Perception / Investigation / Insight,
     initiative and the 2024 initiative score, AC, HP max (average), XP, spell DC and
     attack (declared or 8 + PB + mod).
   - `fivetools::monster()` converts compendium monsters: type, alignment codes, AC
     variants, speeds, defenses with notes (including vulnerabilities), gear,
     spellcasting blocks (at will, per day, per rest, recharge, legendary, spell slots),
     features by section with uses ("4/Day, or 5/Day in Lair", recharge, rest) and
     legendary costs.
   - Roll buttons from tags: attacks (`{@atk}`/`{@atkr}` + `{@hit}`), damage with its
     printed average and type, saves (`{@actSave}` + `{@dc}`, or 2014 "DC 15 Dexterity
     saving throw"), other dice.
   - Checked against the real data (`LEIQVTT_5ETOOLS_DATA=… cargo test -p
     leiqvtt-dnd5e`): the 2024 Lich comes out as printed (AC 20, HP 315, initiative
     +17 (27), saves, Arcana +19, DC 20); all 4,692 monsters convert; 7 story NPCs
     without ability scores warn; 72% of actions (9,040 / 12,471) get roll buttons.
   - Not yet: `_versions` variants, lair actions (`legendaryGroup`), PCs, play state.
   - Not verified: the `wasm32` build (the target isn't installed here).
   - **PC basics (2026-12-20, `checks.rs`):** ability scores kept within 0–30
     (modifier −5 at 0, +10 at 30); proficiency bonus from the character level (+2,
     then +1 at 5, 9, 13, 17, continuing every four levels for homebrew, capped at +20,
     overrides included); save and skill proficiencies chosen on the sheet (none, half,
     proficient, expertise). `check_proficiency()` and `check_bonus()` are the one place
     both sheets ask "is this character proficient?" and "what do I add to the d20?";
     NPC stat blocks keep their declared numbers. `d20_formula()` gives the roll
     (`1d20 + 5`) in the dice parser's form.
   - **Classic sheet, first part (2026-12-20):** the Ficha sub-tab shows the WotC
     sheet's ability, save, skill, proficiency bonus, initiative and passive Perception
     boxes. `GET/PATCH …/documents/{id}/sheet` (only the fields sent change; edits retry
     on a `sheet_version` counter so two editors don't undo each other) and
     `POST …/sheet/rolls` (the server adds the sheet's bonus and posts the roll to the
     chat with a label). `sheet_changed` frames refresh open sheets. The web reads and
     edits through one store (`web/apps/vtt/src/sheet/sheetStore.ts`); `ClassicSheet`
     only lays it out. HP came on 2026-12-29 (CLASS_SHEETS.md §6.12). Not yet: AC, speed, inventory, the other pages;
     expertise and half proficiency are stored and shown but not settable in the UI.
   - **Attacks and spells (2026-12-21, `actions.rs`, `drafts.rs`):** the "Attacks &
     Spellcasting" box, with an Attacks tab and a Spells tab (the spell list of page 3
     comes later and is separate). Each action has an optional attack roll (ability,
     including "finesse" and "spellcasting", proficiency, magic bonus, critical range
     2–20), up to two damage parts (dice + ability + bonus, a type, extra dice on a
     crit), an optional save (spell DC or a fixed one, half damage on a success, other
     effect), range and description. Rules: a critical hit doubles the dice (not the
     modifiers) and adds the crit dice; cantrips use dice by character level; a leveled
     spell cast with a higher slot adds its per-level dice; the sheet has one
     spellcasting ability (spell DC 8 + PB + mod, spell attack PB + mod).
     API: `POST/PUT/DELETE …/sheet/actions[/{id}]`, `POST …/actions/{id}/rolls` (the
     server rolls and posts a `sheet_action` chat card; with "roll damage with the
     attack" off, the card carries a button that rolls the damage later with
     `damage_for`, taking the crit and slot from that card) and `POST …/actions/draft`
     (a compendium weapon or spell as a ready-to-edit action, read with the asker's
     compendium visibility). Real data: 2,920 of 2,922 weapons and 403 of 412 damaging
     spells come with their damage; the other 9 deal flat damage with no dice.
     UI: click a name to roll; a leveled spell that grows with its slot asks for the
     level first; "+ New" (hover) opens Attack or Spell in an editor window (the same
     floating frame as documents); saving switches the box to that kind's tab; "Edit"
     mode turns clicks into "open the editor" until turned off.
     Not yet: advantage/disadvantage, versatile damage (weapons fill in one-handed),
     linking attacks to inventory items, spending spell slots, sheet rolls are always
     public; the compendium search for attacks lists every item, and non-weapons are
     refused when picked.
2. **Storage and REST:** `actors` table, create / read / edit / delete / export,
   NPC from compendium, PC in manual mode. Integration tests.
3. **Play state:** the WebSocket commands above, rests, conditions, counters, and rolls
   through the dice engine.
4. **PC builder:** species, background, classes and levels, subclass, feats, choices,
   HP, multiclass spell slots, proficiencies, starting equipment; needs compendium
   phases 2–3.
5. **Modifiers and inventory:** items with automatic modifiers, attunement, armor AC,
   weight and carrying capacity, currency.

### Decided (2026-12-17)

- Edition: **2014 first** for building characters; NPCs and manual mode take any edition.
- Order: **server-side games first**, then sheets.
- NPC privacy: **nothing until revealed**, piece by piece.
- Other players' PCs: **fully visible** by default.
- Editing PCs: **the owning player edits their own sheet freely** (definition and state,
  level-ups included, no approval step); **the GM can co-edit any PC freely**, like
  Roll20. Other players can read a PC but not edit it.
- Strictness: **warn, never block**; the GM can always override.
- HP: **average by default** for both NPCs and PCs (the stat block's average for a
  monster; the fixed per-level value for a PC). Rolling the formula is an option per
  placement (NPCs) or per level-up (PCs).

- Tokens: **linked / instance**, defaults by kind, **one linked token per actor per
  scene** (see "Tokens and sheets").

### Open questions

- None right now.

---

## 7. Accounts, invites and chat (alpha, 2026-12-17)

**Decided:**
- **The server admin is the GM** of every game. Only the admin creates, edits and deletes
  games, imports content and creates invites. Every new game has the admin as its GM.
- **Admin bootstrap:** `LEIQVTT_ADMIN_USERNAME` / `LEIQVTT_ADMIN_PASSWORD` (or
  `--admin-username` / `--admin-password`) create the admin on start **if none exists**.
  Afterwards they're ignored (changing them does not change the password). Without them
  and without an admin, the server logs a warning.
- **Players: one account per game.** A username is unique within a game; the same name may
  exist in several games. Signing in with credentials that match more than one game
  answers `choose_game`, and the client asks which game.
- **Invites** (game card → *Convidar*):
  - [x] Uses: 1–50. Expiry: 10 minutes, 1 hour, 12 hours, 24 hours.
  - [x] The expiry is stored as an absolute time, so downtime doesn't extend it.
  - [x] Registering (username, optional display name, password) uses one use, in the same
        transaction that creates the account, the PC sheet and the session. A refused
        registration (taken username, short password) uses nothing.
  - [x] At 0 uses or past the expiry, the link answers `invite_invalid` and the invite
        page says so.
  - [x] The link is shown once; the server stores only its SHA-256 hash. Active invites
        are listed with uses left and can be revoked.
- **Chat:** every member sends messages as themselves. Rolls in a game go to the chat as
  "Jane Doe rolou 3d6 +2 cada" plus the dice breakdown, with the roll's visibility:
  public (everyone), GM (roller + admin), hidden (roller only). History and live delivery
  apply the same rule, on the server.
- **Profile** (Settings tab): display name, password change (needs the current one),
  sign out.

**API** (all under `/api/v1`, bearer token unless marked public):

| Endpoint | Who |
|---|---|
| `POST /auth/login` (public), `POST /auth/logout`, `GET`/`PATCH /me` | anyone signed in |
| `GET`/`POST /campaigns/{id}/invites`, `DELETE …/invites/{invite_id}` | admin |
| `GET /invites/{token}`, `POST /invites/{token}/register` | public |
| `GET`/`POST /campaigns/{id}/chat`, `GET /campaigns/{id}/actors` | members |
| `GET /ws` (WebSocket: `hello` → `welcome`, then `chat` events) | members |
| `POST /campaigns`, `PATCH`/`DELETE /campaigns/{id}`, `/compendium/*` | admin |

Error codes: `unauthenticated` (401), `forbidden` (403), `invalid_credentials`,
`username_invalid`, `username_taken`, `display_name_invalid`, `password_too_short`,
`password_too_long`, `current_password_wrong`, `invite_invalid`, `invite_uses_invalid`,
`chat_text_invalid`.

**Not done yet:**
- Login rate limiting; listing and revoking sessions per device.
- Removing a player from a game, or resetting their password (the admin can delete and
  re-invite for now: there's no endpoint yet).
- Opening a sheet from the Documents tab (sheets phase 2).
- Chat commands (`/r 1d20+5`), Markdown, whispers.

---

## 8. Documents (draft, 2026-12-19)

Roll20's journal ("Characters" and "Handouts") in one idea: a **document**. A handout is
a document; a character is a document with a sheet attached. The right sidebar's
Documents tab lists them, and opening one shows it in a floating window.

**Requested:**
- [x] **Title.**
- [x] **Description,** written in Markdown (rich text editing comes later).
- [x] **Image / token:** an image associated with the document.
- [x] **Visibility:**
  - Hidden (default): only the GM sees it.
  - **Reveal:** pops up on the players' screens and stays in their Documents tab.
  - **Reveal temporarily:** pops up for a limited time, then closes; it does not stay in
    their Documents tab.
- [x] **Sheets:** a document can have a PC or NPC sheet attached. Then its window has two
      sub-tabs: **Overview** (title, image, description, visibility) and **Sheet**.
      This is how sheets are opened.
- [x] **Windows:** an open document can be dragged anywhere by holding the left button on
      its title bar.

**Fits with what exists:**
- Sheets (§6) are `actors` rows; today every player gets a PC actor on registration
  (§7). With documents, that would become a document with a PC sheet attached.
- Hidden information stays on the server (AGENTS.md rule 4): a hidden document, or one
  revealed temporarily after it closed, is never sent to players.
- Reveals and edits reach open screens over the WebSocket (`/api/v1/ws`), like chat.

### Phases

- **Phase 1 (the first big implementation):** documents as described here, except where
  marked phase 2 or 3.
- **Phase 2: integrations** with sheets and the compendium (the Sheet sub-tab, NPC
  documents from monsters, links to compendium entries).
- **Phase 3: extra features** (reveal UI for chosen players, token generator, PDFs,
  images from links).

### Decided (2026-12-19)

**Model and ownership**
- One kind of document; the tab groups them into **Characters** (has a sheet) and
  **Handouts**.
- **Creating documents:** the GM always can. A GM setting, *Players can create
  documents*, lets players create them too (**default: no**). Players get their PC
  document on registration either way.
- **Editing:** a document's owner (its creator, the player of a PC, or whoever the GM
  assigned it to, §3.6) and the GM edit it; everyone else reads it at most.
- **GM-only notes:** a second Markdown field, never sent to players.
- **Deleting** a document with a sheet deletes the sheet too, after a confirmation that
  names what goes with it.

**Visibility**
- PC documents are visible to the whole table, whatever the visibility setting (§6:
  other players' PCs are 100% visible).
- **Reveal targets:** the API supports *everyone* or *chosen players* from phase 1; the
  phase 1 UI offers only *everyone*, for both reveal kinds. Choosing players in the UI is
  phase 3.
- **Temporary reveal duration** is a GM setting: 10, 30, 60, 90 or 120 seconds
  (**default: 30**). The popup shows a countdown.
- **Hide again** removes a reveal from players' tabs and closes their open windows.
- **Offline players:** a permanent reveal waits in their tab, with no popup later; a
  temporary one is missed.
- **Show to players** re-pops a document without changing its visibility.
- A temporary popup of a document with a sheet shows the overview only.

**Content**
- **Markdown:** CommonMark plus GFM tables, sanitized; raw HTML is never rendered.
- One image per document; images inside the description come later.
- Links between documents and to compendium entries: phase 2.
- **Images:** direct file uploads in phase 1: PNG, JPEG or WebP, up to 10 MB. This needs
  the asset store (ARCHITECTURE.md §7), built in phase 1. **Images from a link** are
  phase 3 (see below).
- **Token generator (phase 3):** when the image isn't already round, the uploader may make
  a token from it: pick the visible area (like a profile picture crop), and the server
  crops it to a circle and adds a border.

**Organization and windows**
- Search by name plus the two groups; folders later.
- PDFs: phase 3. Monsters from the compendium become NPC documents: phase 2.
- Several documents open at once; clicking one brings it to the front.
- Windows are resizable from a corner grip; no minimize at first. Position and size are
  remembered per document in this browser.
- Live updates over the WebSocket when someone edits an open document.
- Phones: documents open full screen, with the phone layout (later).
- The Sheet sub-tab is a placeholder until phase 2.

- **GM settings are per game,** saved on the server, in a **Players** section of the
  Settings tab that only the GM sees. Settings that grant players something default to
  **no**. Phase 1 settings: *Players can create documents* (no) and *Temporary reveal
  duration* (30 s).

### Phase 1 status (2026-12-19)

Built on the `documents` branch:

- **API** (`crates/protocol/src/document.rs` lists it): list, read, create, edit (whole
  fields, with a `version` check: `409 document_version_conflict`), delete, reveal
  (`permanent` / `temporary`, to everyone or to chosen players), hide, image upload
  (`POST …/assets`, raw bytes, type detected from the content) and image download
  (`GET /api/v1/assets/{id}`, only for those who may see a document using it).
- **Live events:** `document_changed`, `document_removed`, `document_popup` (with
  `seconds` for temporary reveals) and `campaign_changed`, each projected per recipient.
- **Players settings** per game: *Players can create documents*, *Players can delete
  their own sheets* (both off by default) and *Temporary reveal duration*.
- **Creating:** "New ▾" opens on hover with *Document*, *Character sheet* and *NPC
  sheet*. Sheets are GM-only for now (an empty sheet the GM holds). For players the
  button is greyed out with a "locked by the GM" tooltip while creation is off, and it
  locks/unlocks live (`campaign_changed`); a create that races the GM's switch gets
  `document_creation_disabled` and a clear message.
- **Groups:** Characters (PC), NPCs, Handouts and Archived, each collapsible from its
  name (animated; remembered per browser).
- **Archiving:** the GM or the owner moves a document to Archived (for everyone who can
  see it) after a heads-up dialog; the Archived count pumps for whoever archived it.
  Unarchive from the Archived group. Archiving doesn't change the document's `version`.
- **Deleting:** a trash button on each document the user may delete (GM: all; players:
  their handouts, and their PC when the setting allows). The dialog warns that it's
  permanent; a document with a sheet also asks for the sheet holder's name, typed
  exactly (the GM types their own for a GM sheet).
- **Web:** Documents tab (search, Characters / Handouts), floating windows (drag by the
  title bar, corner resize, several open, position remembered), Overview / Sheet tabs,
  editor (title, image, Markdown, GM notes), Reveal / Show for N s / Hide, popups with a
  countdown, and Settings → Players.
- Existing sheets got a document each (migration 0005).

Not done in phase 1:

- [ ] Unused images stay on disk after their document is deleted or the image is
      replaced (no clean-up yet; deleting a game removes its images' rows, and orphan
      files are swept on start).
- [ ] **Later: players changing a sheet's image** (decided 2026-12-26). A cooldown between
      changes, for players only (its length is not decided). The image it replaces is always
      deleted from the server, with a clear warning before the change. It must not delete an
      image still used elsewhere (another document, a scene, the library).
- [ ] Reveal to chosen players in the UI (phase 3; the API has it).
- [ ] Phone layout for windows.

### Images from a link (phase 3): downloaded by the server

When the **server** downloads the image, players' browsers never contact the other site,
so **their IPs don't leak**. The other site sees the server's IP, once. Players then load
the image from our server like any upload.

What it adds is **SSRF** risk: the URL could point at something only the server can reach
(the router's admin page, `127.0.0.1`, other machines on the home network). The download
therefore:
- accepts only `http`/`https` on standard ports;
- resolves the name first and refuses loopback, private, link-local and other reserved
  addresses, and connects to the address it checked (no second lookup);
- follows at most a few redirects, checking each target the same way;
- stops at 10 MB and after a short timeout;
- keeps the file only if it decodes as PNG, JPEG or WebP, then stores it like an upload.

### Open questions

- None right now.

---

## 9. Assets (decided 2026-12-26)

- [x] **Assets tab** in the right sidebar: the game's image library, with an upload button like
      "New document". The GM sees every image; a player sees only their own. Players get the
      tab when they can upload (below). Images uploaded in a document stay out of the library.
- [ ] **Dropping an image file on the grid** asks "Do you wish to upload this <size> asset?".
      The GM's is uploaded and placed where it was dropped (done). A player's only goes to
      approval (with 4c; until then it is refused).
- [x] **Limits:** 50 MB per file (images uploaded in a document stay at 10 MB), and **8,192
      pixels per side** for the GM or **4,096** for players, who don't upload maps. Graphics
      memory depends on pixels, not on the file's size: 4 bytes each, so up to 256 MB and 64 MB
      per image. The server checks both and refuses what is over.
- [ ] **Players' uploads need the GM's approval.** They wait **on the server**, in a separate
      area that isn't part of the library:
  - Only the GM and the player who sent it can open it. The GM's Assets tab lists it under
    **Pending approval** (who, name, size) and loads the image only when the GM opens it.
  - Approved: it moves to the library. Refused: it is deleted at once.
  - Not answered in **5 days**: it is deleted.
  - At most **3 waiting images per player**.
  - Considered and dropped: keeping it in the player's browser until approval. Both would have
    to be online at the same time, and the image would travel three times.
- [x] **Exception:** the image of a document assigned to the player (their sheet, mainly) needs
      no approval, and may become its token. The upload must name that document, and the server
      checks who it is assigned to. Accepted trade-off: everyone may see such an image before the
      GM does; the GM can remove it.
- [x] **Choosing a document's image** opens a menu on hover: *Upload*, or *From game Assets* to
      pick one from the library (decided 2026-12-26). Players see only their own images there,
      so it is empty for them until they can upload to the library.

---

## Notes to sync with ARCHITECTURE.md later

These requirements answer several of its open questions (§16):

- **Game system:** D&D 5e.
- **Grid types:** square first, hex later (§3.9).
- **Audio:** in scope (the jukebox).

When the architecture is next revised, update §16, §8 (layers, jukebox and compendium
entities, per-player current scene), §9 (three fog modes: none / manual / dynamic) and §15
(add compendium and jukebox milestones).

From §6 (sheets), once its open questions are settled: §8 and §7.1 (`Character` becomes
an `actor` with definition / overrides / state; linked and instance tokens), §3 and
AGENTS.md (new pure crate `crates/dnd5e`), §5.4 (actor commands), §5.5 (sheet
visibility), §15 (sheets move from "Later" to a milestone).

---

## Refactor (User requested only)
Should be ignored unless the user is actively refactoring.
- Split and/or shrink function and object sizes, such as `impl RaceEntry{}` at `/crates/dnd5e/src/races.rs`
