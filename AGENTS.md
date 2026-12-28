# AGENTS.md

Guidance for AI coding agents (and humans) working in this repository.
The full design lives in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): read it
before making structural changes.

## What this is

**leiqvtt** is a self-hosted virtual tabletop (VTT) for one GM and a small group
of friends, built as a replacement for Roll20.

- **One Rust binary** serves the web client (static files embedded at build time)
  and a versioned HTTP + WebSocket API.
- **Web client:** TypeScript + **SolidJS** for the UI, and an independent
  **PixiJS 8** tabletop renderer on WebGL2.
- **The API is a public contract.** A future native client must be able to use
  it without any server changes. Treat the web app as *one client among others*, such as:
  - Jellyfin.
  - Navidrome.

> The original Electron-based plan (`vtt-client-architecture-plan.md`) is
> historical input only. Option A (browser client served by the Rust binary)
> is the chosen direction.

## Repository layout

Packages marked *(later)* don't exist yet.

```
crates/protocol   Wire types (REST DTOs, WS messages). Source of truth. Exports TS via ts-rs.
crates/model      Pure game domain: entities, commands -> events, validation. No I/O.
crates/geometry   Visibility polygons, wall raycasting, fog regions. Builds native + wasm32.
crates/compendium Compendium importers (5etools JSON -> entries, `_copy` resolution). Pure.
crates/dnd5e      D&D 5e sheet rules: creature model, derived stats, rollables, 5etools monsters. Pure.
crates/server     axum/tokio server: transport -> services -> domain -> storage (SQLite).
web/packages/client-sdk     Generated protocol types (src/generated) + ApiClient (+ RealtimeClient later).
web/packages/geometry-wasm  (later) wasm-bindgen wrapper around crates/geometry.
web/packages/tabletop       (later) PixiJS renderer. Framework-agnostic, host-agnostic.
web/apps/vtt                The web application (SolidJS 2 + Vite + Paraglide; messages/ holds translations).
docs/                       Architecture, decision records, and brainstorm scratchpad.
```

## Code Style
Should be respected when writing new code and refactoring existing modules.
- Functions should have, roughly, 30-35 lines max, split logic if necessary.
- Many small files: multiple 500 lines files is better than a couple 1000 lines.
- Comments are welcome when they explain the *why*, especially tricky architectural decisions.
- No code duplication. Extract shared logic into a function/module.
- Exception messages must include the offending value and expected shape.
- Clear variable and function names over spartan shortening, such as: `mod_val` > `modifier_value`.

## Logging
- Structured JSON when logging for debugging / observability.
- Plain text only for user-facing CLI output.

## Tests
- When investigating and fixing a bug, write failing tests first, make it pass later (TDD).

## Version control
- Always separate commits by functions, especially if one PR changes multiple modules, even if the user only says "Commit everything and push", or any variation of that.
- Actively suggest changing to a different branch if work gets unrelated enough, such as:
  - Going from adding a new feature on dice rolls to fixing a audio bug at the Jukebox.


## Toolchain and commands

All tools are pinned in `mise.toml` (Rust, Node, pnpm, just, sqlite3). Run `just setup`
once (`mise install` + `pnpm install`). TypeScript, Vite, SolidJS, Biome and Paraglide
are per-project npm dependencies in `web/`, not global tools.

Ports: the server listens on **7354** (`LEIQVTT_BIND` / `LEIQVTT_PORT` to change it); the
Vite dev server runs on **7355** and proxies `/api` to the server.

```bash
just setup        # mise install + pnpm install
just dev          # server on :7354 + Vite on :7355 with hot reload; open http://localhost:7355
just gen          # regenerate TS types from crates/protocol, recompile Paraglide messages
just fmt          # cargo fmt + biome --write
just check        # cargo fmt --check, clippy -D warnings, biome, tsc
just test         # cargo test --workspace, then vitest (web component tests, jsdom)
just build        # web build, then target/release/leiqvtt with the web app embedded
just run          # build, then run the release binary on :7354
just db           # sqlite3 shell on data/leiqvtt.db
```

Notes:
- `just gen` runs ts-rs through `cargo test` (`TS_RS_EXPORT_DIR` is set in
  `.cargo/config.toml`). Commit the generated files in `client-sdk/src/generated/`.
- Paraglide output (`web/apps/vtt/src/paraglide/`) is generated, not committed. Compiling
  it downloads the inlang message-format plugin from jsDelivr on the first run (then cached
  in `project.inlang/cache/`).
- SolidJS is **2.x**: imports and APIs differ from 1.x (`@solidjs/web`, `Loading`,
  `Errored`, two-argument `createEffect`, ...). Read
  `web/apps/vtt/node_modules/solid-js/CHEATSHEET.md` before writing Solid code.
  Two traps that already caused bugs here: signal writes apply on the next tick (after
  `setX(v)`, `x()` still returns the old value, so keep `v`), and a field's `value={…}`
  is re-applied whenever its template updates, so editable form fields get their
  starting text with `ref={initialValue(...)}` instead.

## Architectural rules (do not break these)

1. **Rust defines the protocol.** Every type that crosses the wire lives in
   `crates/protocol`. Never hand-write a TS type that mirrors a Rust wire type.
   Run `just gen` after changing protocol types and commit the generated output.
2. **No browser-only API surface.** No server-rendered HTML, HTMX, or cookie-only
   flows. Auth is a bearer token (`Authorization: Bearer`, or the `hello` frame
   on WebSockets). Everything the web app can do, a native client can do via
   `/api/v1`.
3. **The server is authoritative.** Clients send *commands* (intent); the server
   validates, applies, and broadcasts *events*. Clients never broadcast state
   directly to each other.
4. **Hidden information never leaves the server.** Every outgoing event goes
   through per-recipient projection (`project(event, viewer)`). If a player must
   not see something, it must not be in their payload. Client-side hiding is
   not security.
5. **The protocol describes the game, not the renderer.** Effects, lights and
   templates are data (`kind` + parameters). No PixiJS-specific concepts
   (filters, blend modes, display objects) in protocol or model types.
6. **`crates/model`, `crates/geometry`, `crates/compendium` and `crates/dnd5e` are pure.** No tokio, no sqlx, no
   filesystem, no clock/RNG access except via injected parameters. They must
   compile to `wasm32-unknown-unknown`.
7. **Game rules are written once, in Rust.** Logic needed both client-side and
   server-side (visibility, movement measurement, dice parsing) goes in a shared
   crate and is used on the web via WASM, not reimplemented in TypeScript.
8. **The tabletop renderer does not know its host.** `web/packages/tabletop`
   must not import the UI framework, the app's stores, or `client-sdk` networking.
   It is driven through an explicit interface (`init / setScene / applyEvents /
   setQuality / dispose`) and emits typed input intents.
9. **Keep the UI framework out of the frame loop.** Per-frame and per-token state
   lives in the renderer, not in reactive UI state.
10. **Respect low-end devices and motion preferences.** Every animation (CSS or
    renderer) must be gated by the `motion` setting, and every expensive visual
    effect by the `quality` tier. Render on demand: no continuous ticker when
    nothing is animating.
11. **Additive protocol changes only within `v1`.** New optional fields and new
    message types are fine; renames/removals/semantic changes need a new protocol
    version (see ARCHITECTURE.md §5.6).
12. **Portuguese (pt-BR) first; no hard-coded UI text.** The GUI's default language
    is Brazilian Portuguese, and English is an option. Every user-facing string goes
    through the i18n layer (ARCHITECTURE.md §10.6). Add new strings in **both**
    `pt-BR` and `en-US`. Locale names are always full language-REGION tags
    (`pt-BR`, `en-US`), never a bare language (`pt`, `en`), in file names, code and
    settings. The server never sends translated text: it sends stable codes
    (`error.code`, event types, enum values) and clients translate them.

## Conventions

- **Rust:** stable toolchain, edition 2024. `cargo fmt`; `clippy` must pass with
  `-D warnings`. Errors with `thiserror` in libraries, `anyhow` only in the
  binary's `main`/CLI layer. No `unwrap()`/`expect()` on request paths (`clippy.toml` allows them only in tests).
- **SQL:** `sqlx` with compile-time-checked queries and versioned migrations in
  `crates/server/migrations/`. Never edit an applied migration; add a new one.
- **TypeScript:** `strict: true`, no `any` without a justifying comment. Format and
  lint with Biome. Package manager: pnpm.
- **i18n:** message keys are `snake_case` and grouped by area (`chat_send_button`,
  `fog_mode_manual`). Use plural-aware messages for counts and `Intl` for
  numbers and dates, never string concatenation. Comments, code identifiers,
  commit messages and docs are in English.
- **Wire format:** JSON, `snake_case` field names, tagged enums as
  `{ "type": "...", "data": { ... } }`. IDs are UUIDv7 strings.
- **Tests:** domain logic gets unit tests in its crate; protocol changes get a
  serialization round-trip test; server endpoints get integration tests against
  an in-memory SQLite database.
  Web components that hold form state get vitest tests (`*.test.tsx` next to the
  component, rendered in jsdom with the API mocked).
- **Every bug fix and every new feature comes with relevant tests,** unless the
  behavior is highly impractical to test in code (say why in the commit or PR). A bug
  fix's test must fail without the fix: check that before relying on it.
- **Upstream data mistakes:** every time you find an inconsistency in the 5etools data,
  check the source JSON and document it in [docs/FINDINGS.md](docs/FINDINGS.md), under
  "5etools inconsistencies": where it is and how it should look. Only log what you truly
  believe is human error, not a workaround or a tradeoff for something complex (compare
  equivalent entries and the 5etools code first).
- **Commits:** small and focused, imperative subject line. Do not commit
  generated `dist/`, `pkg/`, `target/`, or `data/`.

## When unsure

- Prefer the simplest thing that keeps the rules above intact. This is a
  hobby-scale, single-server, ~6-concurrent-users system; do not add
  distributed-systems machinery (Redis, message queues, microservices).
- If a change would require breaking one of the architectural rules, stop and
  ask instead of working around it.
- Record significant decisions in ARCHITECTURE.md §14 (Decision log).
