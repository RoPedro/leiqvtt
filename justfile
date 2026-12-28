# leiqvtt task runner. Tools come from mise.toml (`mise install`).

set shell := ["bash", "-euo", "pipefail", "-c"]

port := env("LEIQVTT_PORT", "7354")

# List recipes
default:
    @just --list

# Install toolchain and web dependencies
setup:
    mise install
    pnpm -C web install

# Server on :7354 (or $LEIQVTT_PORT) + Vite dev server on :7355 (open http://localhost:7355)
dev: wasm
    #!/usr/bin/env bash
    set -euo pipefail
    trap 'kill 0' EXIT
    # Dev admin (created only if the dev database has none): dev / dev-password
    LEIQVTT_ADMIN_USERNAME="${LEIQVTT_ADMIN_USERNAME:-dev}" \
    LEIQVTT_ADMIN_PASSWORD="${LEIQVTT_ADMIN_PASSWORD:-dev-password}" \
    LEIQVTT_BIND="127.0.0.1:{{port}}" cargo run -p leiqvtt-server &
    LEIQVTT_API_URL="http://127.0.0.1:{{port}}" pnpm -C web dev

# Compile crates/geometry for the browser into web/packages/geometry-wasm/pkg (not committed)
wasm:
    cargo run -q -p leiqvtt-geometry-wasm

# Regenerate TypeScript types from crates/protocol, the geometry WASM and the GUI messages
gen: wasm
    cargo test -q -p leiqvtt-protocol export_bindings
    pnpm -C web/apps/vtt paraglide

# Format code (Rust + web)
fmt:
    cargo fmt --all
    pnpm -C web fix

# Formatting, lints and type checks
check: wasm
    cargo fmt --all --check
    mkdir -p web/apps/vtt/dist  # embed-web needs the folder to exist, even empty
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    pnpm -C web check

# Run all tests
test: wasm
    cargo test --workspace
    pnpm -C web test

# Release build: web app embedded into one binary at target/release/leiqvtt
build: wasm
    pnpm -C web build
    cargo build --release -p leiqvtt-server --features embed-web

# Build and run the release binary on :7354 (or $LEIQVTT_PORT)
run: build
    LEIQVTT_BIND="0.0.0.0:{{port}}" ./target/release/leiqvtt

# Open the local development database
db:
    sqlite3 data/leiqvtt.db
