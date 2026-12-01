#!/usr/bin/env bash
# Workspace-wide `cargo llvm-cov` wrapper. Single source of truth for what is
# excluded from coverage measurement and the minimum threshold CI enforces.
# Used by `.github/workflows/ci.yml` and (via `rdt coverage`) by local dev.
#
# Outside CI the script re-runs itself inside the compose `rust` service, so the
# database tests reach Postgres in the compose network and no tool is installed
# on the host. In CI (`CI=true`) it runs directly against the service container.
#
# Usage:
#   scripts/coverage.sh profile    # run tests with profiling (no report)
#   scripts/coverage.sh lcov       # emit coverage/rust.lcov
#   scripts/coverage.sh json       # emit coverage/rust.json
#   scripts/coverage.sh summary    # print human-readable per-file table
#   scripts/coverage.sh check      # fail if line coverage < threshold
#   scripts/coverage.sh all        # profile + lcov + json + summary + check
#   scripts/coverage.sh threshold  # print the threshold integer
#
# Adding a new "untestable wiring" file: extend the IGNORE regex below.

set -euo pipefail

cd "$(dirname "$0")/.."

# Exclude code that is runtime wiring and cannot be meaningfully unit-tested:
#   - binary entry points (src/bin/*, src/main.rs)
#   - the arch-tests crate: it tests the repository (it needs git and cargo
#     metadata of the checkout), it is not product code; it has its own CI job
IGNORE='(/bin/|/main\.rs$|/crates/arch-tests/)'

# Minimum line-coverage threshold (percent). CI fails the build below this.
MIN_LINES=90

# The cargo-llvm-cov release the measurement uses. CI keys its tool cache on this file, so a
# new version here is a new cache entry.
LLVM_COV_VERSION=0.8.7

cmd="${1:-help}"

case "$cmd" in
    profile | lcov | json | summary | check | all | threshold) ;;
    *)
        echo "usage: $0 {profile|lcov|json|summary|check|all|threshold}" >&2
        exit 1
        ;;
esac

if [ "$cmd" = "threshold" ]; then
    echo "$MIN_LINES"
    exit 0
fi

# Outside CI and outside the container: hand over to the compose `rust` service.
if [ -z "${CI:-}" ] && [ -z "${RAUCTION_COVERAGE_INNER:-}" ]; then
    tty_flag=()
    if [ ! -t 0 ]; then
        tty_flag=(-T)
    fi
    exec docker compose --profile tools run --rm ${tty_flag[@]+"${tty_flag[@]}"} \
        -e RAUCTION_COVERAGE_INNER=1 rust ./scripts/coverage.sh "$cmd"
fi

# cargo-llvm-cov and the LLVM tools are installed on demand. In the container
# they live in the `rust-target` and `rustup` volumes, so this happens once.
tools_root="${CARGO_TARGET_DIR:-target}/tools"
export PATH="$tools_root/bin:$PATH"
# Always asked for the pinned version: cargo leaves an installed binary of that very version
# alone and replaces any other one, so a restored cache can never keep an older tool.
cargo install cargo-llvm-cov --version "$LLVM_COV_VERSION" --locked --root "$tools_root"
if [ -n "${RAUCTION_COVERAGE_INNER:-}" ]; then
    rustup component add llvm-tools-preview
fi

run_cmd() {
    case "$1" in
        profile)
            cargo llvm-cov --workspace --exclude rauction-arch-tests --no-report --ignore-filename-regex "$IGNORE"
            ;;
        lcov)
            mkdir -p coverage
            cargo llvm-cov report --lcov --output-path coverage/rust.lcov --ignore-filename-regex "$IGNORE"
            ;;
        json)
            mkdir -p coverage
            cargo llvm-cov report --json --output-path coverage/rust.json --ignore-filename-regex "$IGNORE"
            ;;
        summary)
            cargo llvm-cov report --summary-only --ignore-filename-regex "$IGNORE"
            ;;
        check)
            cargo llvm-cov report --fail-under-lines "$MIN_LINES" --ignore-filename-regex "$IGNORE"
            ;;
    esac
}

if [ "$cmd" = "all" ]; then
    for step in profile lcov json summary check; do
        run_cmd "$step"
    done
else
    run_cmd "$cmd"
fi
