# syntax=docker/dockerfile:1.7
# Applies migrations/ to the database in DATABASE_URL and exits.
# Dev and CI only: used by the compose `migrator` service.

FROM rust:1.91-slim-bookworm AS builder
WORKDIR /app
COPY . .
ENV SQLX_OFFLINE=true
RUN cargo build --release -p rauction-migrator

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --uid 10001 migrator
COPY --from=builder /app/target/release/rauction-migrator /usr/local/bin/rauction-migrator
USER 10001
ENTRYPOINT ["/usr/local/bin/rauction-migrator"]
