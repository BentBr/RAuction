#!/usr/bin/env bash
# Regenerate the committed .sqlx/ offline query metadata. Runs in the compose
# `rust` tooling service (next to Postgres), migrates the dev database first and
# installs sqlx-cli into the tooling service's cargo volume on first use.
set -euo pipefail

cd "$(dirname "$0")/.."

# Keep in step with the sqlx version in Cargo.toml [workspace.dependencies].
SQLX_CLI_VERSION="0.9.1"

tty_flag=()
if [ ! -t 0 ]; then
    tty_flag=(-T)
fi

exec docker compose --profile tools run --rm ${tty_flag[@]+"${tty_flag[@]}"} \
    -e SQLX_OFFLINE=false -e SQLX_CLI_VERSION="$SQLX_CLI_VERSION" rust bash -c '
        set -euo pipefail
        if ! cargo sqlx --version 2>/dev/null | grep -q "$SQLX_CLI_VERSION"; then
            cargo install sqlx-cli --version "$SQLX_CLI_VERSION" --locked \
                --no-default-features --features rustls,postgres
        fi
        cargo run -p rauction-migrator
        cargo sqlx prepare --workspace -- --all-targets
    '
