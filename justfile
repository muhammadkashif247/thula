# Thulla task runner. Install: https://github.com/casey/just

default:
    @just --list

# Run the Rust game server on :8080
dev-server:
    cargo run -p thulla-server

# Run the Vite dev server (proxies /api and /ws to :8080)
dev-web:
    pnpm --filter web dev

# Run server and web dev server together; Ctrl-C stops both
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    trap 'kill 0' EXIT
    cargo run -p thulla-server &
    pnpm --filter web dev &
    wait

# Run all tests
test:
    cargo test --workspace
    pnpm --filter web test -- --run

# Release build of server and web app
build:
    cargo build --release
    pnpm --filter web build

# Build and start the full stack in Docker (open http://localhost:8080)
up:
    docker compose up --build

# Stop the Docker stack
down:
    docker compose down
