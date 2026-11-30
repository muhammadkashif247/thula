# syntax=docker/dockerfile:1
# Build context: repo root.
#   docker build -f apps/server/Dockerfile .

FROM lukemathwalker/cargo-chef:latest-rust-1 AS chef
WORKDIR /build

# Compute the dependency recipe. Only Cargo manifests end up in recipe.json,
# so the dependency cache below survives source-only changes.
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Cook (compile) dependencies first, then build the server binary.
FROM chef AS builder
COPY --from=planner /build/recipe.json recipe.json
RUN cargo chef cook --release --package thulla-server --recipe-path recipe.json
COPY . .
RUN cargo build --release --package thulla-server \
    && cp target/release/thulla-server /build/thulla-server

# Distroless: no shell, no package manager. cc-debian12 provides glibc/libgcc,
# which the Rust binary links against.
FROM gcr.io/distroless/cc-debian12 AS runtime
WORKDIR /app
COPY --from=builder /build/thulla-server /app/thulla-server
COPY config/sounds.json /app/config/sounds.json
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/app/thulla-server"]
