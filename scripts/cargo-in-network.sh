#!/usr/bin/env bash
# Run a cargo command inside the compose `rust` tooling service, which sits in
# the same network as postgres and receives its environment from `.env` via
# compose `env_file` (no secret is read from the host shell).
#
# Usage:
#   ./scripts/cargo-in-network.sh test -p rauction-persistence
set -euo pipefail

cd "$(dirname "$0")/.."

# No TTY on stdin (git hooks, CI): compose needs -T or `run` fails to attach.
tty_flag=()
if [ ! -t 0 ]; then
    tty_flag=(-T)
fi

exec docker compose --profile tools run --rm ${tty_flag[@]+"${tty_flag[@]}"} rust cargo "$@"
