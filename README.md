# LeiqVTT

A self-hosted virtual tabletop for D&D 5e, made for a GM and a small group of friends.
One Rust binary serves both the API and the web app. Players just open a link in their
browser. The interface is in Brazilian Portuguese by default, with English available.

> **Status:** early development (milestone M0). Right now the app is a greeting page that
> checks the server is up. See [docs/TODO.md](docs/TODO.md) for planned features.

## Requirements

- [mise](https://mise.jdx.dev/), which installs the pinned toolchain from `mise.toml`:
  Rust, Node.js, pnpm, just and the `sqlite3` command-line tool.
- Linux, macOS or WSL2. Native Windows is untested.

Activate mise in your shell (see `mise activate --help`), or prefix the commands below
with `mise exec --`.

## First-time setup

```bash
git clone <repo-url> leiqvtt
```

```bash
cd leiqvtt
```

```bash
mise trust && just setup
```

`just setup` installs the toolchain (`mise install`) and the web dependencies
(`pnpm install`). The first web build also downloads Paraglide's message-format plugin
from jsDelivr once, so it needs internet access.

## Run for development

```bash
just dev
```

Then open **http://localhost:7355**.

- The Rust server runs on port **7354**. The Vite dev server runs on **7355**, reloads
  the page as you edit, and forwards `/api` to the server.
- Press `Ctrl+C` to stop both.
- Server data (the SQLite database, and later uploaded assets) goes in `./data/`.

## Run a release build

```bash
just run
```

Then open **http://localhost:7354**.

`just run` builds the web app, embeds it into a single binary at `target/release/leiqvtt`,
and starts it. To only build:

```bash
just build
```

The binary is self-contained. Copy it to your server and run it:

```bash
./leiqvtt --bind 0.0.0.0:7354 --data-dir /var/lib/leiqvtt
```

### Configuration

| Flag         | Environment variable | Default        | Meaning                              |
|--------------|----------------------|----------------|--------------------------------------|
| `--bind`     | `LEIQVTT_BIND`       | `0.0.0.0:7354` | Address and port to listen on        |
| `--data-dir` | `LEIQVTT_DATA_DIR`   | `./data`       | Where the database and assets live   |
| —            | `LEIQVTT_LOG`        | `info,leiqvtt_server=debug` | Log filter (`tracing` syntax) |

`just dev` and `just run` also accept `LEIQVTT_PORT` to change the port, for example
`LEIQVTT_PORT=8000 just run`.

### Hosting behind a reverse proxy

LeiqVTT doesn't handle TLS itself. Put it behind Caddy, Traefik or nginx, and make sure
the proxy forwards WebSocket upgrades. A minimal Caddyfile:

```
vtt.example.com {
    reverse_proxy 127.0.0.1:7354
}
```

Back up the data directory to back up everything.

## Other commands

```bash
just          # list all recipes
just check    # formatting, lints (clippy, Biome) and type checks
just test     # run tests
just fmt      # format Rust and web code
just gen      # regenerate TypeScript types from the Rust protocol crate
just db       # open the development database in sqlite3
```

To check the server from the command line:

```bash
curl http://localhost:7354/api/v1/health
```

## Project layout

```
crates/protocol   API types (source of truth; TypeScript types are generated from it)
crates/model      game rules and domain logic
crates/geometry   grid math, vision and fog of war
crates/server     the server binary (axum + SQLite)
web/apps/vtt      the web app (SolidJS + Vite; translations in messages/)
web/packages/     shared web packages (client SDK, …)
docs/             architecture, decisions and feature backlog
```

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the system is designed, and why.
- [docs/TODO.md](docs/TODO.md): the feature backlog.
- [AGENTS.md](AGENTS.md): rules and conventions for contributors, human or AI.
