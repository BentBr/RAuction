# syntax=docker/dockerfile:1.7
# Applies migrations/ to the database in DATABASE_URL and exits.
# Used by the compose `migrator` service in development and CI, and published as
# `rauction-migrator` for the production stack.

# rustup comes from the 1.91 image; the toolchain that actually builds is the
# nightly pinned in rust-toolchain.toml, installed in its own cached layer.
FROM rust:1.91-slim-bookworm AS toolchain
WORKDIR /app
COPY rust-toolchain.toml ./
RUN rustup show active-toolchain || rustup toolchain install

FROM toolchain AS builder
ENV SQLX_OFFLINE=true
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY migrations ./migrations
COPY .sqlx ./.sqlx
# Cache mounts keep the registry and compiled dependencies between builds.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked -p rauction-migrator \
    && cp target/release/rauction-migrator /usr/local/bin/rauction-migrator

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --uid 10001 migrator
COPY --from=builder /usr/local/bin/rauction-migrator /usr/local/bin/rauction-migrator
USER 10001
ENTRYPOINT ["/usr/local/bin/rauction-migrator"]
