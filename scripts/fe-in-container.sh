#!/usr/bin/env bash
# Run a pnpm command of the frontend inside the compose `node` tooling service, so nothing is
# installed on the host.
#
# Usage:
#   ./scripts/fe-in-container.sh install
#   ./scripts/fe-in-container.sh openapi-codegen   # regenerate src/api/schema.d.ts from fe/openapi.json
#   ./scripts/fe-in-container.sh test
#   ./scripts/fe-in-container.sh lint
#   ./scripts/fe-in-container.sh exec vitest run tests/money.test.ts
set -euo pipefail

cd "$(dirname "$0")/.."

# The pnpm version is the one pinned in fe/package.json ("packageManager": "pnpm@x.y.z").
pnpm_version="$(sed -n 's/.*"packageManager": "pnpm@\([0-9.]*\)".*/\1/p' fe/package.json)"
if [ -z "$pnpm_version" ]; then
    echo "fe/package.json has no packageManager entry for pnpm" >&2
    exit 1
fi

# `docker compose` interpolates the whole file, so the required database password of the
# postgres service needs a value even though `--no-deps` never starts it. A real value in
# the environment or in the git-ignored .env always wins.
export POSTGRES_PASSWORD="${POSTGRES_PASSWORD:-fe-wrapper-placeholder}"

# No TTY on stdin (git hooks, CI): compose needs -T or `run` fails to attach.
tty_flag=()
if [ ! -t 0 ]; then
    tty_flag=(-T)
fi

exec docker compose --profile tools run --rm --no-deps ${tty_flag[@]+"${tty_flag[@]}"} node sh -c \
    'corepack enable && corepack prepare "pnpm@$0" --activate >/dev/null && exec pnpm "$@"' \
    "$pnpm_version" "$@"
