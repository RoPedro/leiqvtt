# VTT Client Architecture: Recommended Plan

## Executive recommendation

Build the first client with **Electron + React + TypeScript + PixiJS**,
backed by a **Rust server**.

This is a pragmatic fit for a lightweight virtual tabletop (VTT):
Electron provides a cross-platform desktop shell, Chromium provides
GPU-accelerated graphics APIs, and PixiJS provides a mature 2D rendering
foundation. Keep the renderer independent of Electron so it can later be
reused by a browser client or a native Rust client.

Do not begin with a native GPUI client solely to pursue theoretical
performance. First establish real performance requirements and benchmark
representative tabletop scenes. Electron's memory overhead is real, but
its rendering capabilities are sufficient for the expected workload when
the application is structured well.

## 1. Recommended technology stack

  -----------------------------------------------------------------------
  Area                    Recommendation          Responsibility
  ----------------------- ----------------------- -----------------------
  Server                  Rust, Tokio, Axum       Authoritative game
                                                  state, sessions,
                                                  persistence, networking

  Realtime protocol       WebSockets              Game-state updates and
                                                  player interactions

  Desktop shell           Electron                Packaging, window
                                                  management, OS
                                                  integration

  UI                      React + TypeScript      Character sheets,
                                                  menus, settings, admin
                                                  interface

  Tabletop renderer       PixiJS 8                Map, tokens, layers,
                                                  lighting and visual
                                                  effects

  Initial graphics API    WebGL 2                 Broadly compatible
                                                  GPU-accelerated
                                                  rendering

  Optional future         WebGPU                  Additional GPU
  graphics API                                    capabilities where
                                                  supported

  Background computation  Web Workers             CPU-intensive
                                                  client-side
                                                  calculations

  Optional native         Rust compiled to        Specific, measured CPU
  computation             WebAssembly             bottlenecks

  Shared contracts        TypeScript              Client/server message
                          protocol/model package, and game-model
                          with generated or       consistency
                          validated Rust          
                          equivalents             
  -----------------------------------------------------------------------

Treat WebGL 2 as the initial compatibility baseline. WebGPU can be
evaluated later; it should not be a mandatory dependency at the start.

## 2. Separate the UI from the tabletop renderer

React should manage conventional application UI:

-   Character sheets
-   Inventory and journals
-   Menus and toolbars
-   Settings
-   Session and connection status
-   Dungeon Master and server-admin panels

React should **not** manage individual tokens, map tiles, particles, or
per-frame animation state.

The tabletop should be a dedicated rendering engine, using PixiJS. It
should own the render loop, scene graph, camera, input-to-world
coordinate conversion, textures, render textures, and visual effects.

This avoids triggering React component updates for every frame or every
small movement on the map.

## 3. Rendering capabilities

PixiJS with WebGL 2 is a suitable foundation for:

-   Large map images and tiled backgrounds
-   Grid rendering
-   Tokens and token selection
-   Panning and zooming
-   Fog of war
-   Vision and lighting overlays
-   Spell cones, circles, lines, and other targeting templates
-   Masks, blending, and transparency
-   Animated spell effects and particles
-   Custom GLSL shader effects

A possible scene/layer arrangement:

1.  Map background and terrain
2.  Grid
3.  Static map objects
4.  Fog of war
5.  Lighting and visibility overlays
6.  Tokens and creatures
7.  Spell templates and targeting indicators
8.  Particles and transient visual effects
9.  Interaction overlays, selection outlines, and measurement guides

The exact order may change depending on compositing requirements. Keep
layer responsibilities explicit so visibility, update frequency, and
rendering policy can be controlled independently.

## 4. Fog of war and lighting

A practical initial approach is to use GPU textures and masks:

1.  Render the map normally.
2.  Render a fog texture over the map.
3.  Generate visibility masks from the relevant player vision.
4.  Apply those masks to the fog layer.
5.  Composite the resulting layers.

For spell templates, generate geometry for cones, circles, lines, and
polygons, then render them as translucent overlays.

Use shaders for effects that benefit from per-pixel GPU work, such as
animated borders, glow, distortion, or procedural textures. Keep
gameplay rules and authoritative visibility decisions separate from the
visual effect implementation.

Do not assume every calculation belongs on the GPU. Profile the workload
and choose CPU, worker, or GPU implementations based on measured
results.

## 5. Performance principles

The main risks are avoidable work and poor update boundaries, not simply
the use of JavaScript.

-   Keep React out of the frame loop.
-   Avoid rebuilding textures or geometry unnecessarily.
-   Update only the layers affected by a change.
-   Cache static map content where appropriate.
-   Separate static and frequently changing scene content.
-   Use spatial partitioning to avoid checking every object for every
    query.
-   Move expensive CPU calculations to Web Workers.
-   Avoid excessive temporary object allocation in hot paths.
-   Measure frame time, memory use, draw calls, and network traffic with
    realistic scenes.
-   Test on a range of Windows hardware and GPU vendors, not only the
    development machine.

Electron uses more memory than a minimal native application because it
includes Chromium and its supporting processes. Treat this as a known
trade-off and measure it under realistic use.

Hardware acceleration is generally available through Chromium, but it is
not guaranteed on every device or driver configuration. Include
diagnostics and a fallback path for unsupported or problematic graphics
configurations.

## 6. Rust and WebAssembly: use selectively

The Rust server is a good fit for authoritative state, networking,
persistence, and server-side rules.

On the client, start with TypeScript. Introduce Rust/WASM only when
profiling identifies a CPU-bound operation that benefits from it.

Potential candidates include:

-   Complex geometry operations
-   Visibility polygon calculations
-   Large-scale spatial queries
-   Repeated computationally expensive rules calculations

Do not move ordinary UI logic or GPU rendering into WASM merely because
the backend is written in Rust. WASM does not replace WebGL or WebGPU;
it is primarily an option for computation.

## 7. Suggested project structure

``` text
project/
├── server/
│   └── rust-backend/
│       ├── api/
│       ├── sessions/
│       ├── game-state/
│       ├── persistence/
│       └── protocol/
│
├── client/
│   ├── desktop/
│   │   └── electron/
│   │
│   ├── ui/
│   │   └── react/
│   │
│   └── tabletop/
│       ├── renderer/
│       ├── scene/
│       ├── camera/
│       ├── input/
│       ├── geometry/
│       ├── lighting/
│       ├── fog-of-war/
│       ├── tokens/
│       └── effects/
│
└── shared/
    ├── protocol/
    └── game-model/
```

The exact repository layout is flexible. The important boundary is that
the tabletop renderer is its own package, not code embedded directly in
the Electron application.

## 8. Keep the tabletop renderer independent of Electron

**This is a foundational architectural decision.**

The tabletop renderer should be a standalone TypeScript package that
accepts game state and input, manages its own rendering lifecycle, and
produces the tabletop visuals. It should not depend on Electron APIs,
Node.js modules, Electron-specific IPC, or desktop window-management
code.

Electron should be an application host, not a dependency of the
rendering engine.

A useful conceptual boundary is:

``` text
Electron application
    ├── Desktop integration
    ├── Application lifecycle
    ├── Secure IPC boundary
    └── Web application
          ├── React UI
          └── Tabletop renderer package
                ├── Scene and camera
                ├── Map and token rendering
                ├── Fog and lighting
                ├── Spell templates
                └── Visual effects
```

The renderer should communicate through explicit interfaces, such as:

-   `initialize(canvas, options)`
-   `resize(width, height, pixelRatio)`
-   `setScene(sceneState)`
-   `applyUpdate(update)`
-   `handleInput(input)`
-   `dispose()`

These are illustrative API names, not a requirement to adopt these exact
signatures.

Keep platform-specific capabilities behind interfaces. For example,
asset loading, file access, persistence, and clipboard access should be
provided by the host application or a separate adapter, rather than
accessed directly from the renderer.

### Why this matters

Keeping the renderer independent gives the project several options:

-   **Electron desktop client:** use the renderer inside the Electron
    application.
-   **Browser client:** mount the same renderer in a normal web
    application.
-   **Native Rust client:** potentially reuse the same game protocol and
    game model while replacing the rendering implementation.
-   **Renderer testing:** run the renderer in a browser-based
    development harness without launching Electron.
-   **Independent optimization:** benchmark and improve rendering
    without coupling changes to desktop integration.

A future native Rust client may not be able to reuse the PixiJS renderer
directly. That is acceptable: the valuable reusable assets are the
protocol, game model, rules, and renderer-independent behavior. The
renderer boundary prevents the first implementation from making Electron
an irreversible architectural dependency.

## 9. Suggested implementation sequence

1.  **Define the shared game model and protocol.** Specify the
    authoritative server state, client messages, update semantics, and
    versioning.
2.  **Build a browser-based renderer prototype.** Use PixiJS to render a
    map, grid, camera, and a few tokens.
3.  **Establish the renderer package boundary.** Keep it independent of
    Electron from the beginning.
4.  **Add core interaction.** Implement selection, dragging, panning,
    zooming, and measurement tools.
5.  **Add visual systems incrementally.** Implement fog of war,
    visibility, lighting, spell templates, and effects as separate
    systems.
6.  **Integrate the Rust backend.** Add WebSocket synchronization and
    authoritative state handling.
7.  **Wrap the web application in Electron.** Add packaging, desktop
    integration, updates, and secure IPC only where needed.
8.  **Profile representative scenes.** Test realistic maps, token
    counts, effects, and network conditions on target Windows machines.
9.  **Optimize measured bottlenecks.** Use workers, caching, spatial
    partitioning, shader improvements, or Rust/WASM only where profiling
    justifies them.
10. **Evaluate WebGPU and native alternatives later.** Make those
    decisions from compatibility and performance data rather than
    assumptions.

## Final decision

Start with:

**Rust backend + Electron desktop shell + React/TypeScript UI +
independent PixiJS tabletop renderer + WebGL 2.**

This provides a cross-platform path with a mature 2D graphics ecosystem
and a comparatively fast development cycle. It also preserves the option
to add a browser client or build a native client later without tying the
core game protocol and model to Electron.

The key architectural rule is: **Electron hosts the application; it does
not own the tabletop renderer.**
