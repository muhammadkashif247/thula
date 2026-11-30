# syntax=docker/dockerfile:1
# Single-container image: the Rust server also serves the built React app.
# Build context: repo root.
#   docker build -t thulla .

# --- Stage 1: build the web app ---------------------------------------------
FROM node:22-alpine AS web
WORKDIR /repo
RUN corepack enable && corepack prepare pnpm@11.29.0 --activate

# Dependencies first (cached unless manifests or the lockfile change).
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/web/package.json apps/web/package.json
COPY packages/shared-types/package.json packages/shared-types/package.json
RUN pnpm install --frozen-lockfile

COPY . .
RUN pnpm --filter web build

# --- Stages 2-3: build the server with cargo-chef caching -------------------
FROM lukemathwalker/cargo-chef:latest-rust-1 AS chef
WORKDIR /build

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /build/recipe.json recipe.json
RUN cargo chef cook --release --package thulla-server --recipe-path recipe.json
COPY . .
RUN cargo build --release --package thulla-server

# --- Final: distroless runtime ----------------------------------------------
# cc-debian12 provides glibc and libgcc for the Rust binary. No shell.
FROM gcr.io/distroless/cc-debian12 AS runtime
WORKDIR /app
COPY --from=builder /build/target/release/thulla-server /app/thulla-server
COPY config/sounds.json /app/config/sounds.json
COPY --from=web /repo/apps/web/dist /app/web

ENV WEB_DIST=/app/web \
    SOUNDS_CONFIG=/app/config/sounds.json \
    PORT=10000 \
    RUST_LOG=info
EXPOSE 10000
ENTRYPOINT ["/app/thulla-server"]
