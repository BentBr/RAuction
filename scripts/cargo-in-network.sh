#!/usr/bin/env bash
# Run a cargo command inside the compose `rauction` network so integration
# tests can reach postgres at its service-name hostname.
#
# Usage:
#   ./scripts/cargo-in-network.sh test -p rauction-persistence
#
# The container reuses persistent docker volumes for the cargo registry, git
# checkouts, and the workspace target/ so successive runs reuse compiled deps.
# DATABASE_URL must be exported by the caller (it carries the password, which
# lives only in .env); it is passed through by name, never written here.
set -euo pipefail

cd "$(dirname "$0")/.."

NETWORK=rauction_default
IMAGE=${RUST_IMAGE:-rustlang/rust:nightly}

# Bring the dependency services up so the network exists. Safe if already up.
docker compose up -d postgres >/dev/null

exec docker run --rm \
    --network "$NETWORK" \
    -v "$(pwd):/workspace" \
    -v rauction-target:/workspace/target \
    -v rauction-cargo-registry:/usr/local/cargo/registry \
    -v rauction-cargo-git:/usr/local/cargo/git \
    -w /workspace \
    -e DATABASE_URL \
    -e RUSTFLAGS="" \
    "$IMAGE" \
    cargo "$@"
