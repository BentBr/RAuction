# syntax=docker/dockerfile:1.7
# The scanner service: scan loop, catalogue sync and pruning. No port, no volume;
# it needs the database URL and the Blizzard credentials from the environment.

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
    cargo build --release --locked -p rauction-scanner \
    && cp target/release/rauction-scanner /usr/local/bin/rauction-scanner

FROM debian:bookworm-slim
# The HTTPS client needs the CA bundle; it comes from the builder image instead of apt.
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
RUN useradd --system --no-create-home --uid 10001 scanner
COPY --from=builder /usr/local/bin/rauction-scanner /usr/local/bin/rauction-scanner
USER 10001
ENTRYPOINT ["/usr/local/bin/rauction-scanner"]
