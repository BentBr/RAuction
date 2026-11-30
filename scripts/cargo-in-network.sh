#!/usr/bin/env bash
# Run a cargo command inside the compose `rust` tooling service, which sits in
# the same network as postgres and receives its environment from `.env` via
# compose `env_file` (no secret is read from the host shell).
#
# Usage:
#   ./scripts/cargo-in-network.sh test -p rauction-persistence
set -euo pipefail

cd "$(dirname "$0")/.."

exec docker compose --profile tools run --rm rust cargo "$@"
