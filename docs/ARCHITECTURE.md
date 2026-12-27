# leiqvtt Architecture

Status: **accepted baseline**, 2026-12-16.

leiqvtt is a self-hosted virtual tabletop for one GM and a small group of players.
It replaces Roll20 for a private group: maps, tokens, dynamic fog of war, lighting,
visual effects, dice and chat. It runs on the GM's own infrastructure.

---

## 1. Goals and non-goals

### Goals

- **One deployable artifact:** a single Rust binary (or container) with a data directory.
- **Zero-install for players:** open a link in a browser and play. A PWA on phones comes later.
- **GPU-rendered tabletop:** dynamic fog of war, lighting and shader effects on WebGL2.
- **Runs on low-end hardware:** quality tiers, render-on-demand, and motion effects that can be switched off.
- **Client-agnostic API:** a future native client (for example Rust + wgpu) uses the same
  `/api/v1` with no server changes, and reuses the shared Rust crates directly.
- **Authoritative server:** the server enforces game rules and hidden information.

### Non-goals (for now)

- Multi-tenant hosting, horizontal scaling, or thousands of concurrent users.
  The target is one server, a handful of campaigns and about 2–8 concurrent users.
- A plugin marketplace or full rules automation for every game system.
- An Electron/desktop wrapper. If one is ever wanted, Tauri wrapping the same web
  app is the preferred path (§14, D-02).
- Voice and video. Players use Discord or similar.

---

## 2. System overview

```
                 ┌──────────────────────────── leiqvtt (single binary) ────────────────────────────┐
 Browser / PWA   │                                                                                 │
 ┌───────────┐   │  ┌──────────────┐   ┌───────────────┐   ┌──────────────┐   ┌──────────────────┐ │
 │ web app   │◄──┼─►│ transport    │──►│ services      │──►│ model        │   │ storage          │ │
 │ (UI +     │   │  │  HTTP /api/v1│   │  (use cases,  │   │ (pure domain,│   │  SQLite (sqlx)   │ │
 │ tabletop) │   │  │  WS   /api/v1│   │  room actors) │   │  geometry)   │   │  assets on disk  │ │
 └───────────┘   │  │  static web  │   └───────┬───────┘   └──────────────┘   └────────▲─────────┘ │
                 │  └──────────────┘           └─────────────────────────────────────────┘           │
 Native client   │         ▲                                                                       │
 (future) ───────┼─────────┘   same /api/v1, same bearer tokens, same protocol crate                │
                 └─────────────────────────────────────────────────────────────────────────────────┘
                          ▲ TLS terminated by the GM's reverse proxy (Caddy / Traefik / nginx)
```

The web app is *served by* the binary, but it is just a client of the API. Nothing in
the API exists only for the web app.

---

## 3. Repository layout

```
leiqvtt/
├── Cargo.toml                     # Rust workspace
├── justfile                       # task runner (dev, gen, check, test, build)
├── crates/
│   ├── protocol/                  # wire types: REST DTOs + WS messages (serde, ts-rs)
│   ├── model/                     # pure domain: entities, commands → events, validation
│   ├── geometry/                  # visibility polygons, raycasting, fog regions (native + wasm32)
│   ├── compendium/                # pure importers: 5etools JSON → entries (_copy resolution)
│   ├── dnd5e/                     # pure 5e sheet rules: creatures, derived stats, rollables
│   └── server/                    # the binary: axum, tokio, sqlx, assets, CLI
│       ├── migrations/
│       └── src/
│           ├── main.rs            # CLI entry (serve, admin create, invite create, ...)
│           ├── config.rs
│           ├── transport/         # http routes, ws handler, static file serving, auth extractor
│           ├── services/          # use cases: auth, campaigns, scenes, assets, rooms
│           ├── rooms/             # per-campaign actor: live state, command handling, fan-out
│           ├── projection.rs      # per-recipient event filtering
│           └── storage/           # repositories (traits + SQLite impls), asset store
├── web/                           # pnpm workspace
│   ├── packages/
│   │   ├── client-sdk/            # generated TS types + ApiClient + RealtimeClient
│   │   ├── geometry-wasm/         # wasm-bindgen wrapper around crates/geometry
│   │   └── tabletop/              # PixiJS 8 renderer (framework- and host-agnostic)
│   └── apps/
│       └── vtt/                   # the web app: UI shell, panels, settings, PWA
└── docs/
    └── ARCHITECTURE.md
```

**Dependency direction:**

```
protocol  ◄── model ◄── server
geometry  ◄── model           (model uses geometry for movement/visibility rules)
geometry  ◄── geometry-wasm ◄── web/apps/vtt (via a Web Worker)
protocol  ──ts-rs──► client-sdk ◄── web/apps/vtt
tabletop  ◄── web/apps/vtt    (tabletop depends on nothing but PixiJS + its own types)
```

`model` and `geometry` are pure: no async runtime, no I/O, no ambient clock or RNG.
They must compile to `wasm32-unknown-unknown`. This lets the server, the web client
(through WASM) and a future native client share them.

---

## 4. Server

### 4.1 Stack

| Concern        | Choice                                                   |
|----------------|----------------------------------------------------------|
| Runtime        | tokio                                                    |
| HTTP / WS      | axum (with `tower-http` for compression, tracing, limits)|
| Database       | SQLite through `sqlx` (compile-time checked queries)     |
| Password hash  | `argon2` (Argon2id)                                      |
| Static assets  | `rust-embed` (web app embedded in release builds)        |
| OpenAPI        | `utoipa`; spec served at `/api/v1/openapi.json`          |
| Logging        | `tracing` + `tracing-subscriber`                         |
| CLI            | `clap`                                                   |

### 4.2 Layers

1. **Transport** (`transport/`): parses HTTP and WS input, authenticates, maps errors to
   status codes or error frames. It contains no game logic.
2. **Services** (`services/`): use cases such as "create invite", "upload asset" or
   "join room". They coordinate storage and rooms.
3. **Rooms** (`rooms/`): live game state, one actor per active campaign (§4.3).
4. **Model** (`crates/model`): pure functions `apply(state, command, ctx) -> Result<Vec<Event>>`.
5. **Storage** (`storage/`): repository traits with SQLite implementations, plus the asset store.

### 4.3 Room actors (real-time concurrency)

Each campaign with at least one connected user has a **room**: a tokio task that owns
the campaign's live state (loaded scenes, connected members, sequence counters).

- Connections send commands to the room over an `mpsc` channel.
- The room handles commands **one at a time**, so there are no locks around game state
  and ordering is deterministic.
- The room calls `model::apply`, persists the result, assigns sequence numbers, projects
  each event per recipient (§5.5), and pushes the result into each connection's outbound
  channel.
- When the last member leaves, the room flushes and shuts down. State reloads from
  SQLite on the next join.
- Slow clients have bounded outbound queues. On overflow the connection is told to
  resync (§5.4) instead of blocking the room.

At this scale one task per campaign is far more than enough. No Redis, no message broker.

---

## 5. Protocol

### 5.1 Transports

| Transport                   | Used for                                                                   |
|-----------------------------|----------------------------------------------------------------------------|
| `HTTP /api/v1/...`          | Auth, account, campaigns, scene management, asset upload/download, history |
| `WS /api/v1/ws`             | Live play: commands in, events out                                         |
| `GET /api/v1/assets/{hash}` | Immutable, content-addressed binary assets                                 |
| `GET /*`                    | The embedded web app (SPA fallback to `index.html`)                        |

### 5.2 REST conventions

- JSON bodies with `snake_case` fields. IDs are UUIDv7 strings. Timestamps are RFC 3339 UTC.
- Errors use one shape: `{ "error": { "code": "invite_expired", "message": "..." } }`.
  The `code` values are stable and part of the contract.
- Every endpoint is described in OpenAPI (generated by `utoipa`), so a native client can
  generate bindings or just use `crates/protocol`.

### 5.3 WebSocket envelope

The client opens the socket, then authenticates and negotiates in the first frame.
Browsers cannot set headers on WebSockets; native clients use the same mechanism for
consistency.

```jsonc
// client → server (first frame)
{ "type": "hello", "data": { "protocol": 1, "token": "…", "campaign_id": "…", "client": "leiqvtt-web/0.1.0" } }

// server → client
{ "type": "welcome", "data": { "protocol": 1, "server": "0.1.0", "user": { … }, "role": "gm" } }
{ "type": "snapshot", "data": { "scene_id": "…", "seq": 1041, "scene": { … } } }
```

During play:

```jsonc
// client → server: a command (intent), with a client-chosen id for correlation
{ "type": "command", "data": { "id": "c-17", "cmd": { "type": "token_move", "data": { "token_id": "…", "to": { "x": 1200, "y": 640 } } } } }

// server → client: events, in order, per scene
{ "type": "event", "data": { "scene_id": "…", "seq": 1042, "cause": "c-17", "ev": { "type": "token_moved", "data": { … } } } }

// server → client: command rejected (validation or permission)
{ "type": "rejected", "data": { "cause": "c-17", "error": { "code": "not_token_owner", "message": "…" } } }
```

Encoding is JSON at first. The envelope is encoding-independent, so MessagePack can be
negotiated in `hello` later if profiling justifies it.

### 5.4 Commands, events, ordering and resync

- **Commands** are requests (`token_move`, `wall_create`, `roll_dice`, `chat_send`,
  `fog_reveal`, …). They may be rejected.
- **Events** are facts (`token_moved`, `wall_created`, `dice_rolled`, …). They are only
  produced by the server.
- Each scene has a monotonically increasing **`seq`**. A client applies events in `seq`
  order. If it sees a gap, or the server tells it to, it sends `resync` and receives a
  fresh `snapshot`.
- **Optimistic UI:** the client may preview a move locally (for example while dragging).
  It reconciles when the matching `cause` event or `rejected` frame arrives.
- Campaign-wide streams such as chat and dice use their own `seq` under a `campaign`
  scope, not a `scene_id`.

### 5.5 Per-recipient projection (hidden information)

Every outgoing event and snapshot goes through:

```rust
fn project(event: &Event, viewer: &Viewer, scene: &SceneState) -> Option<ProjectedEvent>
```

- **GM** gets everything.
- **Players** get nothing about GM-only entities (hidden tokens, GM layer, GM notes,
  secret rolls), with private fields of other players' entities stripped.
- If an entity becomes visible to a player (revealed by the GM, or entering vision in
  phase 2 of §9), the player receives a synthesized `*_appeared` event with the full
  entity. When it stops being visible they get `*_vanished`.

This is the *only* place visibility policy is enforced. The client never receives data
it isn't allowed to show.

### 5.6 Versioning

- The **major protocol version** appears in the path (`/api/v1`) and in `hello.protocol`.
- Within `v1`, only **additive** changes are allowed: new optional fields, new message
  types, new enum variants that clients may ignore. Clients must ignore unknown fields
  and unknown event types.
- Renames, removals or semantic changes require `v2`. The server may serve `v1` and `v2`
  side by side during a transition.
- `welcome` carries the server version, and clients show a "please refresh" banner on
  mismatch. Because the web app is embedded in the binary it rarely falls behind, but
  native clients will.

### 5.7 TypeScript generation

`crates/protocol` derives `ts_rs::TS` on all wire types. `just gen` exports them to
`web/packages/client-sdk/src/generated/`. The generated files are committed, and CI
fails if they are stale. Hand-written TypeScript never redefines a wire type.

---

## 6. Authentication and authorization

### 6.1 Accounts

*Alpha model (D-19); details in docs/TODO.md §7.*

- **The admin is the GM.** One server-wide `admin` account manages content and games and
  is the GM of every game. It is created on start from `LEIQVTT_ADMIN_USERNAME` /
  `LEIQVTT_ADMIN_PASSWORD` when no admin exists yet; afterwards those are ignored.
- **Players have one account per game.** The admin creates an invite link
  (`/invite/{token}`) with a number of uses (1–50) and an expiry (10 min, 1 h, 12 h,
  24 h), stored as a fixed time so server downtime doesn't extend it. Opening it, a player
  picks a username and password **for that game**; that uses one use and creates their PC
  sheet. At 0 uses or past the expiry the link does nothing. The same username may exist
  in several games; signing in then asks which game.
- **Passwords** are hashed with Argon2id. *Not done yet:* login rate limiting.

### 6.2 Sessions

- Login returns an **opaque random session token** (256-bit). The server stores only its
  hash, together with the user, creation time, last use and a label ("Firefox on Windows").
- Clients send it as `Authorization: Bearer <token>` on HTTP, and in the `hello` frame on
  WebSockets. The same mechanism works for the browser and native clients.
- The web app stores the token in `localStorage`. The XSS risk is mitigated by a strict
  CSP: no inline scripts, no third-party origins, and user content rendered as text or
  sanitized Markdown only.
- Sessions last 30 days. Logging out revokes the session. *Not done yet:* listing and
  revoking sessions per device.

### 6.3 Roles

- **Alpha (D-19):** `admin` (the GM of every game; manages content and games) and
  `player` (belongs to exactly one game). Separate per-campaign GM roles can come later.
- **Entity-level:** ownership. A player may control tokens and characters they own.
  The GM controls everything.

Permission checks live in `model` (pure, testable). Services pass the viewer's role into
`apply`.

---

## 7. Persistence and assets

### 7.1 Database

- SQLite in WAL mode at `<data_dir>/leiqvtt.db`, with migrations embedded via
  `sqlx::migrate!`.
- Core tables: `users`, `sessions`, `invites`, `campaigns`, `campaign_members`, `scenes`,
  `tokens`, `walls`, `lights`, `fog_explored`, `characters`, `chat_messages`, `rolls`,
  `assets`.
- Scene contents are stored as normal rows, not one big JSON blob, so a single token move
  is a single-row update. Flexible per-entity data (token bars, sheet fields) goes in a
  JSON column.
- Backups: copy the data directory, or use `leiqvtt backup <file>` (SQLite online backup
  API plus a tar of the assets).

### 7.2 Assets

- Uploads (maps, token art, handouts, audio later) are stored at
  `<data_dir>/assets/{sha256[0..2]}/{sha256}`. Duplicate uploads are stored once.
- They are served at `/api/v1/assets/{sha256}` with
  `Cache-Control: public, max-age=31536000, immutable`.
- **Asset URLs are capabilities.** A 256-bit hash can't be guessed, and the server only
  sends a player an asset hash when the player is allowed to see the entity that uses it.
  Fetching an asset therefore needs no auth header, so `<img>`, PixiJS loaders, the PWA
  cache and native clients all work the same way.
- The server checks the MIME type on upload (images, later audio) and enforces a size
  limit. It generates thumbnails and downscaled variants (for low quality tiers) on
  upload and stores them as separate content-addressed assets.

---

## 8. Domain model (initial)

```
Campaign ─┬─ members (User + role)
          ├─ Scene* ─┬─ map (asset hash, size, grid: type/size/offset/units)
          │          ├─ Token*   (asset, position, size, rotation, layer, owner, hidden, vision, bars)
          │          ├─ Wall*    (segment, kind: wall/door/window/terrain, door state)
          │          ├─ Light*   (position, radius bright/dim, color, animation kind)
          │          ├─ Template* (shape: circle/cone/line/rect, origin, params, owner)
          │          ├─ Effect*  (kind + params, position/attachment, lifetime)
          │          └─ FogExplored (per player: polygon set)
          ├─ Character* (owner, name, sheet: JSON per system template)
          ├─ ChatMessage*
          └─ Roll* (expression, results, visibility: public/gm/self)
```

- **Layers:** `map`, `objects`, `tokens`, `gm`. The `gm` layer is never projected to players.
- **Dice:** expressions are parsed and rolled on the server (`model::dice`, RNG injected).
  The client may use the same parser through WASM for syntax highlighting or validation.
- **Effects** are declarative: `{ "kind": "fireball_burst", "params": { "radius": 20, "color": "#ff6a00" } }`.
  The renderer maps `kind` to an implementation and ignores kinds it doesn't know.
  The server never sends shader code or renderer configuration.

---

## 9. Visibility, fog of war and lighting

### 9.1 The geometry crate

`crates/geometry` implements:

- Visibility polygons from a point against wall segments (angular sweep), with vision
  range limits and door/window semantics.
- Light area polygons (the same algorithm, with a radius).
- Polygon boolean operations for explored-fog accumulation (via the `geo` crate, which
  compiles to WASM).
- Spatial indexing for walls (a grid or R-tree) so a query never scans every wall.

It is compiled natively for the server and to WASM (`web/packages/geometry-wasm`) for the
browser. The browser runs it in a **Web Worker** so heavy recomputation never blocks the
main thread.

### 9.2 Authority

- **Phase 1 (M4):** players receive walls and lights for the current scene, which the
  client needs to render vision. Hidden tokens are filtered by the GM's `hidden` flag.
  Explored-fog regions are computed and stored **server-side** per player, using the
  same crate.
  *Trade-off:* a determined player could inspect the wall layout. That is acceptable for
  a group of friends.
- **Phase 2 (later):** the server also filters *tokens* by each player's current vision
  (§5.5 `*_appeared`/`*_vanished`), so enemies out of line of sight never reach a
  player's client.

### 9.3 Rendering pipeline (client)

1. Map and objects render normally.
2. The worker returns visibility and light polygons for the player's vision sources.
3. Polygons are rasterized into a **vision render texture**. The explored region (from
   the server) goes into an **explored texture**.
4. A fog shader composites three states: unexplored (opaque), explored but not visible
   (dimmed, desaturated), and visible (lit by the light texture).
5. Recompute only when a vision source moves, a wall or door changes, or a light changes.
   Never recompute every frame.

The GM sees everything, with an optional "view as player" toggle.

---

## 10. Web client

### 10.1 App (`web/apps/vtt`)

- TypeScript (strict) + Vite.
- **UI framework: SolidJS** (§14, D-07). Requirements: good performance on
  low-end devices, motion that can be disabled, and a future phone/PWA target.
- The app owns UI state: the current campaign and scene, chat, dice log, panels,
  settings, character sheets. It owns the `RealtimeClient` and forwards scene events
  to the tabletop.
- Styling uses CSS variables and a `data-motion` attribute on `<html>`, so every
  transition can be turned off globally.

### 10.2 Client SDK (`web/packages/client-sdk`)

- Generated protocol types (§5.7).
- `ApiClient`: a typed `fetch` wrapper for REST.
- `RealtimeClient`: WebSocket lifecycle, `hello`, reconnect with backoff, `seq` tracking,
  gap detection and resync, and command id correlation.
- No UI framework or renderer dependency. It is reusable by a Tauri shell, tests or bots.

### 10.3 Tabletop renderer (`web/packages/tabletop`)

A standalone PixiJS 8 package. It never imports the UI framework, the app's stores or the
network layer.

```ts
interface Tabletop {
  init(canvas: HTMLCanvasElement, opts: TabletopOptions): Promise<void>;
  resize(width: number, height: number, pixelRatio: number): void;
  setScene(snapshot: SceneSnapshot, viewer: ViewerInfo): void;
  applyEvents(events: SceneEvent[]): void;
  setQuality(settings: QualitySettings): void;   // tier + motion
  setTool(tool: ToolId): void;                   // select, measure, wall, template, ...
  on(handler: (intent: TabletopIntent) => void): Unsubscribe; // e.g. "move token X to (x,y)"
  dispose(): void;
}
```

**Built so far** (2026-12-26): the square grid, pan, zoom and fit, as `createTabletop()`,
`resize`, `setScene(id)`, `fit`, `zoomTo`, `zoomBy` and `dispose`. The rest of the interface
above comes with what needs it.

- **World coordinates are grid cells** (D-22). At 100 % zoom a cell is 70 CSS pixels.
- The app passes the geometry WASM in; the package doesn't import it.
- **Images** (2026-12-27): `setScene` takes the whole scene and works out what changed. The app
  gives a `loadImage` function and hears `onSelect` and `onMoveImages`; `setEditable` turns
  editing on for the GM. Each file is on the graphics card once, with mipmaps, and only while
  the viewed scene uses it. Larger images than the card can hold are shrunk.
- PixiJS runs without its event, accessibility and DOM layers, and with its internal ticker
  stopped: the renderer draws one frame per change. It also uses PixiJS's no-`eval` mode,
  because of the server's Content-Security-Policy.

- **Layers** (in z-order): map → grid → objects → fog → lighting → tokens → templates →
  effects/particles → interaction overlays (selection, measurement, pings).
- **Input:** Pointer Events only, which cover mouse, pen and touch. Gestures: drag,
  two-finger pan, pinch zoom.
- **Intents, not mutations:** a dragged token emits `TabletopIntent.moveToken`. The app
  turns that into a protocol command. The renderer shows a local preview until the
  server confirms or rejects the move.
- **Effects registry:** `kind → EffectImpl`, with each implementation declaring its
  minimum quality tier and a reduced-motion fallback (static glyph or no-op).

### 10.4 Performance, quality and motion

| Setting   | Values                          | Default                                       |
|-----------|---------------------------------|-----------------------------------------------|
| `quality` | `auto`, `low`, `medium`, `high` | `auto` (from a GPU probe plus frame-time sampling) |
| `motion`  | `full`, `off`                   | `off` if `prefers-reduced-motion`, else `full` |

- **Render on demand:** the PixiJS ticker runs only while something animates (a drag, a
  pan, an active effect or an animated light). Otherwise the canvas is static, which
  saves battery on phones and laptops.
- `low`: lower renderer resolution scale, half-resolution fog and light textures, no
  shader effects, a particle budget of 0, and map textures served as downscaled variants.
- `medium` / `high`: progressively full resolution, soft fog edges, animated lights,
  particles and shader effects.
- **Motion** is the "Disable animations" checkbox in the Settings tab. Until the user chooses,
  it follows the system setting (`prefers-reduced-motion`, which browsers take from the OS,
  e.g. Windows "Animation effects"). An explicit choice is saved in this browser and wins
  over the system. It is applied as `data-motion` on `<html>` (`web/apps/vtt/src/motion.ts`).
  A middle "reduced" level was dropped for now; it can come back if needed.
- `motion: off` disables UI transitions, light flicker, particles and animated effects.
  Gameplay-relevant feedback (pings, targeting) falls back to static indicators.
- An in-app diagnostics panel shows FPS, frame time, draw calls, texture memory and the
  WebGL renderer string, to help debug a friend's slow laptop.

### 10.5 PWA and mobile (later milestone)

- Web app manifest plus a service worker. The service worker caches the app shell and
  content-addressed assets (safe because they are immutable).
- A responsive layout with a phone mode focused on viewing the map, moving your own
  token, rolling dice, chat and your character sheet. GM tools stay desktop-first.
- WebGL2 is the baseline (supported on current iOS Safari and Android Chrome). WebGPU is
  an optional future backend through PixiJS, never a requirement.

### 10.6 Internationalization (i18n)

The app is made for Brazilian Portuguese speakers. **`pt-BR` is the default and source
language**, and `en-US` is the second language.

**Locale naming:** always a full BCP 47 language-REGION tag (`pt-BR`, `en-US`, and later
`pt-PT`, `es-ES`, …), never a bare language (`pt`, `en`). This applies to message file
names, the Paraglide locale list, the stored user preference and any API field that
carries a locale.

- **Library: Paraglide JS** (inlang) (§14, D-14). Messages are written in
  plain JSON files, one per language (`web/apps/vtt/messages/pt-BR.json`, `en-US.json`),
  which keeps the familiar JSON workflow. At build time Paraglide **compiles them into
  typed functions** (`m.chat_send_button()`, `m.tokens_selected({ count })`):
  - **Type-safe:** a missing or misspelled key, or a missing parameter, is a compile error.
  - **Tree-shaken:** only the messages actually used end up in the bundle, with no
    runtime dictionary lookups. That fits the low-end and phone goals (§10.4, §10.5).
  - **Plurals** use `Intl.PluralRules`, which matters for Portuguese (for example
    "1 token selecionado" vs "3 tokens selecionados").
  - **Framework-agnostic:** plain functions that work in SolidJS components and anywhere
    else.
- **Language selection:** stored as a **per-user preference on the server** (it follows
  the user across devices), cached locally for instant startup. A new user or a logged-out
  screen defaults to `pt-BR`, not to the browser's language. Switching languages takes
  effect immediately.
- **Formatting:** numbers, dates and relative times use `Intl` with the active locale
  (`1.234,5` in pt-BR, `1,234.5` in en-US).
- **The server sends no translated text.** It sends stable codes (`error.code`, event
  types, enum values such as `fog_mode`), and each client translates them. This keeps the
  API language-neutral for a future native client (§11). The only exceptions are
  server-side texts outside the API, such as CLI output and logs, which stay in English.
- **The renderer has no text of its own.** Any labels the tabletop shows (token names,
  measurement units, tool hints) are passed in by the host app, already translated
  (rule 8 in AGENTS.md).
- **User and imported content is not translated.** Chat, notes, token names and
  compendium entries appear in whatever language they were written in. 5etools data
  is in English; a pt-BR compendium would be a separate import.
- **CI check:** every key in `pt-BR.json` must exist in `en-US.json` and the other way
  round. If a key is missing at runtime anyway, the app falls back to `pt-BR`.
- **Distance units follow the game data, not the GUI language.** The official pt-BR
  D&D books use meters (1.5 m per square) and the English ones use feet (5 ft), but
  leiqvtt never picks a unit from the language and never converts values. The unit
  comes from the compendium data the campaign uses: 5etools data uses feet
  (`"walk": 30`, `darkvision 60 ft.`), so the campaign uses feet even with a pt-BR GUI.
  A compendium written in meters would make the campaign use meters. Details are in
  TODO.md §3.1; see also §14, D-15.

---

## 11. Native client compatibility (the contract)

Rules that keep a future native client feasible without server changes:

1. **Everything is in `/api/v1`.** No feature exists only as server-rendered HTML or a
   browser-specific flow.
2. **One auth mechanism:** a bearer token over HTTP and in the WS `hello` frame. There is
   no cookie or CSRF dependency.
3. **Rust is the protocol's source of truth.** A native Rust client depends on
   `crates/protocol` directly. Clients in other languages use the OpenAPI spec plus the
   documented WS messages.
4. **Shared logic is reusable.** A native client links `crates/model` (rules, dice) and
   `crates/geometry` (visibility) instead of porting TypeScript.
5. **Renderer-agnostic data:** effects, lights and templates are declarative. A native
   renderer (wgpu/Bevy) implements the same `kind`s its own way.
6. **Assets are plain HTTP GETs** of immutable, content-addressed URLs.
7. **Versioning is explicit** (§5.6). Native clients can lag behind the server safely
   within a major version.

**What stays client-specific:** the UI and the renderer. A native client rewrites those,
as any native client would, but writes no new networking, rules or visibility code.

**Cost compared with a browser-only design:** small. It amounts to token auth instead of
cookie sessions, ts-rs generation instead of hand-written types, and the discipline of
§5.6. None of these slow down building the web client.

---

## 12. Build, configuration and deployment

### 12.1 Development

- Toolchain pinned in `mise.toml`: Rust 1.100.1, Node 26 LTS, pnpm 12, just, sqlite3 CLI.
  The server bundles its own SQLite (via `sqlx`), so the CLI is only for inspection.
- **Ports:** the server listens on **7354** by default. It is unassigned at IANA and not a
  default of any common software (checked 2026-12-16); the well-known VTT and dev ports
  (Foundry 30000, Vite 5173, 3000, 8000, 8080, …) are avoided on purpose. The Vite dev
  server uses **7355**.
- `just dev` runs the server on 7354 and Vite on 7355. Vite proxies `/api` (including
  WebSocket upgrades) to 7354, so you get hot reload in the browser against the real server.
- Without the `embed-web` feature (normal debug builds) the server does not embed the web
  app and answers non-API paths with a hint to use the Vite dev server.

### 12.2 Release

1. `just wasm`: geometry WASM. (`just gen` also regenerates the protocol TS types.)
2. `pnpm -C web build`: builds `web/apps/vtt/dist`.
3. `cargo build --release -p leiqvtt-server --features embed-web` embeds `dist/` through
   `rust-embed`. `just build` runs steps 1 to 3.
4. Result: one binary, `leiqvtt`. A multi-stage Dockerfile produces a small image.

### 12.3 Configuration

**Today (M0):** command-line flags or environment variables: `--bind` /
`LEIQVTT_BIND` (default `0.0.0.0:7354`), `--data-dir` / `LEIQVTT_DATA_DIR` (default
`./data`), and `LEIQVTT_LOG` for the log filter.

**Planned:** a `leiqvtt.toml` file, overridable by `LEIQVTT_*` environment variables:

```toml
bind = "0.0.0.0:7354"
data_dir = "/var/lib/leiqvtt"
public_url = "https://vtt.example.com"   # used in invite links and CSP
max_upload_mb = 50
log = "info"
```

TLS terminates at the reverse proxy, which must forward WebSocket upgrades. The server
also accepts direct TLS through `rustls`, optionally, for setups without a proxy.

---

## 13. Testing strategy

| Level        | What                                                                                              | Tooling                               |
|--------------|---------------------------------------------------------------------------------------------------|---------------------------------------|
| Domain       | `model::apply`, permissions, dice, projection rules                                               | `cargo test`, property tests (`proptest`) for geometry |
| Protocol     | Serde round-trips, snapshot tests of JSON shape (to catch accidental breaking changes)            | `insta`                               |
| Server       | HTTP + WS integration against in-memory SQLite, including multi-client scenarios (GM + 2 players, hidden token never reaches a player) | `tokio::test`, `tokio-tungstenite` |
| Client SDK   | Reconnect, gap detection and resync logic                                                         | `vitest`                              |
| Renderer     | Visual harness page with fixture scenes; benchmark scenes for profiling                           | Vite dev page, later Playwright screenshots |
| End-to-end   | Login → join → move token → second client sees it                                                 | Playwright (later)                    |

---

## 14. Decision log

| ID   | Decision                                                                                         | Status   |
|------|--------------------------------------------------------------------------------------------------|----------|
| D-01 | Browser client served by a single Rust binary (Option A), not a separate Electron client          | Accepted |
| D-02 | If a desktop app is ever needed, wrap the web app with Tauri rather than Electron                 | Accepted (deferred) |
| D-03 | The Rust `protocol` crate is the source of truth for wire types; TS is generated via ts-rs        | Accepted |
| D-04 | Bearer session tokens for all clients; WS authenticates via the `hello` frame                     | Accepted |
| D-05 | Visibility and fog geometry live in a Rust crate, compiled to WASM for the web client             | Accepted |
| D-06 | Login via GM-issued invite links plus username/password (Argon2id)                                | Accepted |
| D-07 | UI framework: **SolidJS**. Rationale: no virtual DOM, fine-grained updates and a small runtime (good for low-end devices and frequent live updates like chat and initiative), familiar JSX. Alternatives: Svelte 5 (equally viable), React (largest ecosystem, heavier runtime). Only `web/apps/vtt` depends on this choice. Version: Solid **2.x** (2.0.5 at M0); its Vite plugin is still a prerelease (`vite-plugin-solid@3.0.0-next.27`), so upgrade it when 3.0 is stable. | Accepted |
| D-08 | PixiJS 8 on WebGL2 as the renderer baseline; WebGPU optional later                                | Accepted |
| D-09 | SQLite (sqlx) for persistence; no external database                                              | Accepted |
| D-10 | JSON wire encoding; MessagePack negotiable later via `hello`                                      | Accepted |
| D-11 | One actor (tokio task) per active campaign owns its live state                                    | Accepted |
| D-12 | Asset URLs are content-addressed capabilities (no auth header needed for GET)                     | Accepted |
| D-13 | GUI is internationalized; `pt-BR` is the default and source language, `en-US` is optional. Locales are always full language-REGION tags (`pt-BR`, `en-US`), never bare languages. The server sends codes, never translated text | Accepted |
| D-14 | i18n library: **Paraglide JS** (JSON message files compiled into typed, tree-shaken functions). Alternatives: `@solid-primitives/i18n` (runtime dictionaries, simpler, no compile step), i18next (largest ecosystem, heaviest runtime), Fluent (most expressive grammar, unfamiliar format) | Accepted |
| D-15 | Distance units come from the compendium data the campaign uses (feet for 5etools data), never from the GUI language. Values are not converted | Accepted |
| D-16 | Compendium: 5etools JSON is the importer (FightClub XML documented only). Parsing and `_copy` resolution live in the pure `crates/compendium`; the server stores entries in SQLite as JSONB plus per-kind columns and a contentless FTS5 index (docs/TODO.md §1). Compendium queries use runtime-checked `sqlx::query` like the rest of the server so far; compile-time checking needs `sqlx-cli` offline data (`.sqlx/`), not set up yet | Accepted |
| D-18 | D&D 5e sheet rules live in the pure `crates/dnd5e` (not in `crates/model`, which stays system-neutral; dice are in `model::dice`). A sheet is a declared `Creature` + `Overrides` → `Derived`; roll buttons are read from 5etools tags only. When sheets go on the wire (phase 2), `crates/protocol` depends on `crates/dnd5e` and exports these types through ts-rs, so the protocol stays the single source of wire types | Accepted |
| D-19 | Accounts for the alpha: the server admin is the GM of every game and is created from `LEIQVTT_ADMIN_USERNAME` / `LEIQVTT_ADMIN_PASSWORD` on first start. Players have **one account per game**, created through an invite (uses + fixed-time expiry); registering also creates their PC sheet. Commands go over REST (`POST …/chat`, `POST …/rolls`); the WebSocket (`/api/v1/ws`, `hello` frame with the bearer token) only delivers events, each filtered per recipient | Accepted |
| D-20 | Documents (handouts and characters) are one kind of record; a sheet hangs off a document. Images are stored as files under `data/assets/` with a row per image, uploaded as raw bytes and served only to those who may see a document using them (or for a temporary reveal's duration). Live events go through one per-game hub (`live.rs`) and are re-read and projected for each connection before sending | Accepted |
| D-17 | A **campaign** in the API and database is a **game** in the GUI (`/api/v1/campaigns`, table `campaigns`). Each has a rules edition (`2014` default, `2024`) and a distance unit (`feet` default, `meters`) | Accepted |
| D-21 | Scenes for the first version: commands go over REST and events through the existing per-game hub, with a **sequence number per scene** instead of a full room actor. Each connection remembers the scene it views; `welcome` and `scene_opened` carry a snapshot, `scene_event` the changes after it. Players may change a scene only while the GM is connected and viewing it. Undo histories are per person, in memory, 50 actions, and refuse to undo what someone else changed since | Accepted |
| D-22 | World coordinates, on the wire too, are in **grid cells** (square: 1 × 1), not pixels: the GM lines map images up by resizing them to the grid, so a cell size setting would do nothing. Scenes have **no edges**; "fit" shows what is in the scene. The geometry WASM is built by a program in the workspace (`crates/geometry-wasm`, with `wasm-bindgen-cli-support`) instead of the wasm-bindgen CLI, so `Cargo.lock` keeps both halves at the same version | Accepted |
| D-23 | Image library: uploads without a document go to the game's library (GM only for now, 50 MB); uploads that name a document stay out of it (its owner or the GM, 10 MB). At most 8,192 pixels per side, 4,096 for players. The server makes a 256 px WebP thumbnail of each library image, decoding one at a time, because lists can't load originals of up to 256 MB decoded. Files stay under `assets/<id>`, not content-addressed as §7.2 planned. | Accepted |
| D-24 | Images on scenes are rows with a rectangle in cells, a layer (`map` or `tokens`), a `z` and a lock. The **server** decides the size of what is placed; snapping is in `crates/geometry`, used by the server when placing and by the web client while dragging (WASM). One request changes several images, all or none: one `scene_event` with the whole images, and one step to undo. Undo keeps each image before and after, and applies the first only if the second is still true for all. A player may load an image while they may open a scene that shows it. Images dropped from a document note which one in the database, not on the wire: step 5 makes tokens of them | Accepted |

---

## 15. Roadmap

| Milestone | Scope |
|-----------|-------|
| **M0 Skeleton** | Cargo + pnpm workspaces, `justfile`, server serving the embedded app, `/api/v1/health`, ts-rs pipeline, geometry-wasm build, CI (fmt, clippy, tsc, tests) |
| **M1 Accounts** | Bootstrap admin, invites, login and sessions, campaigns and membership, basic app shell |
| **M2 Tabletop basics** | Scenes, map upload, grid, tokens, pan/zoom, drag with live sync, snapshot/seq/resync |
| **M3 Chat and dice** | Chat, server-side dice expressions, roll visibility (public/GM/self) |
| **M4 Vision and fog** | Walls/doors editor, geometry crate, dynamic fog of war, explored fog persisted per player, lights |
| **M5 GM tools** | GM layer, hidden tokens, templates (cone/circle/line), measurement, pings, view-as-player |
| **M6 Effects and polish** | Effect registry, particles, shader effects, quality tiers, motion settings, diagnostics panel |
| **M7 Mobile** | PWA manifest and service worker, responsive phone layout, touch gestures polish |
| Later | Character sheets for a specific system, handouts, audio, undo/history, vision-filtered tokens (§9.2 phase 2), MessagePack, native client |

---

## 16. Open questions

- **Game system(s):** which ruleset(s) the character sheets and dice macros should target
  first (D&D 5e, Pathfinder 2e, something else?).
- **Grid types:** square only at first, or hex from the start?
- **Audio:** is ambient music or sound part of the scope, or does Discord cover it?
