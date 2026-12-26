# LeiqVTT

A self-hosted virtual tabletop for D&D 5e, made for a GM and a small group of friends.
One Rust binary serves both the API and the web app. Players just open a link in their
browser. The interface is in Brazilian Portuguese by default, with English available.

> **Status:** early development (milestone M0). The app is a clickable prototype: sign in
> with `dev` / `dev` (mock, not real security), then the content import, games list
> (stored on the server) and in-game layout. See [docs/TODO.md](docs/TODO.md) for planned features.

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
| `--admin-username` | `LEIQVTT_ADMIN_USERNAME` | — | Admin (GM) account to create on start if none exists |
| `--admin-password` | `LEIQVTT_ADMIN_PASSWORD` | — | Its password (at least 8 characters) |

**The admin account.** The admin runs the server and is the GM of every game: only the
admin creates games, imports content and invites players. Set the two `ADMIN` variables
for the first start; once the admin exists they're ignored. `just dev` creates `dev` /
`dev-password` in the dev database. Players join through invite links (game card →
*Convidar*), with one account per game.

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

Images can be up to 50 MB. nginx refuses anything over 1 MB unless told otherwise: set
`client_max_body_size 50m;`.

Back up the data directory to back up everything.

## Run with Docker

Docker with the Compose plugin is all the host needs: no Rust or Node. From the
repository root:

```bash
printf 'LEIQVTT_ADMIN_USERNAME=mestre\nLEIQVTT_ADMIN_PASSWORD=choose-a-password\n' > .env
docker compose up -d --build
```

Then open **http://localhost:7354** and sign in as the admin. The `.env` file is only
needed for the first start, which creates the admin account. The first build takes several minutes (it compiles
the web app and the server); later builds reuse the cache.

- **Data** lives in the `leiqvtt-data` volume (database, assets, imports). It survives
  `docker compose down` and rebuilds; back it up to back up everything.
- **Port:** set `LEIQVTT_PORT` (e.g. in a `.env` file next to `compose.yml`) to publish
  another port: `LEIQVTT_PORT=8000 docker compose up -d`.
- **Logs:** `docker compose logs -f`. Set `LEIQVTT_LOG=debug` for more detail.
- **Update:** `git pull`, then `docker compose up -d --build`.
- **Compendium command line** inside the container:
  `docker compose exec leiqvtt leiqvtt compendium list`.
- The web build downloads the Paraglide message-format plugin from jsDelivr, so building
  the image needs internet access.

## Continuous integration

GitHub Actions ([.github/workflows/ci.yml](.github/workflows/ci.yml)) runs on every push
and on pull requests to `master`:

| Event | Lint + tests (Rust and web) | Docker image |
|---|---|---|
| Pull request to `master` | yes | built, not pushed |
| Push to `master` (a merged PR) | yes | pushed as `latest` and `sha-<commit>` |
| Push to any other branch | yes | pushed as `dev-<branch>` and `dev-<commit>` |

The image is built only after both lint-and-test jobs pass. To push to Docker Hub, set in
the repository's **Settings → Secrets and variables → Actions**:

- secret `DOCKERHUB_USERNAME`: your Docker Hub user name
- secret `DOCKERHUB_TOKEN`: a Docker Hub access token with *Read & Write* access
- variable `DOCKERHUB_REPOSITORY`: the image name, for example `yourname/leiqvtt`

Without them, pushes to branches fail at the Docker login step; pull requests still build.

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

### Importing rules content (compendium)

LeiqVTT reads the JSON data of a [5etools](https://5e.tools) copy that you have. It ships
no rules content itself. Zip the 5etools folder (or just its `data/` folder) and upload it
from the web app: on first sign-in, or with **Import content** on the games page.

On the server you can also use the command line, with the folder or a ZIP:

```bash
./target/release/leiqvtt compendium import ~/Downloads/5etools.zip
```

Import only some sources with `--source` (repeat it), for example `--source MM --source XPHB`.
Then:

```bash
./target/release/leiqvtt compendium list
```

```bash
./target/release/leiqvtt compendium search "fire bolt"
```

```bash
./target/release/leiqvtt compendium remove MM
```

These use the same `--data-dir` (default `./data`) as the server. Phase 1 imports
monsters, spells, conditions, diseases and statuses.

## Project layout

```
crates/protocol   API types (source of truth; TypeScript types are generated from it)
crates/model      game rules and domain logic
crates/geometry   grid math, vision and fog of war
crates/compendium reads rules content (5etools JSON) for the compendium
crates/server     the server binary (axum + SQLite)
web/apps/vtt      the web app (SolidJS + Vite; translations in messages/)
web/packages/     shared web packages (client SDK, …)
docs/             architecture, decisions and feature backlog
```

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the system is designed, and why.
- [docs/TODO.md](docs/TODO.md): the feature backlog.
- [AGENTS.md](AGENTS.md): rules and conventions for contributors, human or AI.
