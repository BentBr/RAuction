# syntax=docker/dockerfile:1.7
# The API service: the read-only HTTP API on port 8080. It needs the database URL
# from the environment; it holds no secret of its own. The healthcheck runs the
# binary itself (`--healthcheck`), so the image carries no curl or wget.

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
COPY .sqlx ./.sqlx
# Cache mounts keep the registry and compiled dependencies between builds.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked -p rauction-api \
    && cp target/release/rauction-api /usr/local/bin/rauction-api

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --uid 10001 api
COPY --from=builder /usr/local/bin/rauction-api /usr/local/bin/rauction-api
USER 10001
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/usr/local/bin/rauction-api", "--healthcheck"]
ENTRYPOINT ["/usr/local/bin/rauction-api"]
