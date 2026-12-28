# Builds with or without BuildKit (no cache mounts), so any Docker works.
#
# leiqvtt: one image, one binary. The web app is built first and embedded into the
# server at compile time (`embed-web`), so the runtime image holds only the binary.
#
#   docker compose up -d          (see compose.yml)
#   docker build -t leiqvtt .     (image only)
#
# Versions match mise.toml.

ARG RUST_VERSION=1.100.1
ARG NODE_VERSION=26.15.0
ARG PNPM_VERSION=12.29.0

# ── 1. Geometry for the browser (Rust → WASM) ───────────────────────────────
FROM rust:${RUST_VERSION}-slim-trixie AS wasm
RUN rustup target add wasm32-unknown-unknown
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
RUN cargo run --locked -p leiqvtt-geometry-wasm

# ── 2. Web app (SolidJS + Vite) ─────────────────────────────────────────────
FROM node:${NODE_VERSION}-slim AS web
ARG PNPM_VERSION
RUN npm install --global pnpm@${PNPM_VERSION}
WORKDIR /src/web

# Dependencies first, so source edits don't reinstall them.
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
COPY web/apps/vtt/package.json apps/vtt/
COPY web/packages/client-sdk/package.json packages/client-sdk/
COPY web/packages/geometry-wasm/package.json packages/geometry-wasm/
COPY web/packages/tabletop/package.json packages/tabletop/
RUN pnpm install --frozen-lockfile

COPY web/ ./
COPY --from=wasm /src/web/packages/geometry-wasm/pkg packages/geometry-wasm/pkg
# Compiling the Paraglide messages downloads its message-format plugin from jsDelivr
# once, so this step needs network access.
RUN pnpm build

# ── 3. Server (Rust), with the web app embedded ─────────────────────────────
FROM rust:${RUST_VERSION}-slim-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
COPY --from=web /src/web/apps/vtt/dist web/apps/vtt/dist
RUN cargo build --release --locked -p leiqvtt-server --features embed-web \
    && cp target/release/leiqvtt /usr/local/bin/leiqvtt

# ── 4. Runtime ──────────────────────────────────────────────────────────────
FROM debian:trixie-slim
RUN useradd --system --uid 10001 --home-dir /data --shell /usr/sbin/nologin leiqvtt \
    && mkdir /data && chown leiqvtt:leiqvtt /data
COPY --from=server /usr/local/bin/leiqvtt /usr/local/bin/leiqvtt

USER leiqvtt
# The database, uploaded assets and imports all live in /data: mount a volume there.
ENV LEIQVTT_BIND=0.0.0.0:7354 \
    LEIQVTT_DATA_DIR=/data
VOLUME ["/data"]
EXPOSE 7354
ENTRYPOINT ["leiqvtt"]
