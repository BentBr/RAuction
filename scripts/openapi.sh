#!/usr/bin/env bash
# The OpenAPI document of the API, generated from the annotations in `rauction-api`.
#
# Outside CI the generator runs inside the compose `rust` service (without starting
# Postgres), so nothing is installed on the host. In CI (`CI=true`) it runs directly.
#
# Usage:
#   scripts/openapi.sh write   # regenerate fe/openapi.json (creates fe/ if needed)
#   scripts/openapi.sh check   # fail when fe/openapi.json differs from the generated document
#   scripts/openapi.sh print   # print the generated document to stdout
set -euo pipefail

cd "$(dirname "$0")/.."

DOCUMENT="fe/openapi.json"
cmd="${1:-help}"

case "$cmd" in
    write | check | print) ;;
    *)
        echo "usage: $0 {write|check|print}" >&2
        exit 1
        ;;
esac

# Print the generated document. `print` is also the in-container entry point.
generate() {
    if [ -n "${CI:-}" ] || [ -n "${RAUCTION_OPENAPI_INNER:-}" ]; then
        cargo run --quiet --locked -p rauction-openapi
    else
        docker compose --profile tools run --rm --no-deps -T -e RAUCTION_OPENAPI_INNER=1 \
            rust ./scripts/openapi.sh print
    fi
}

case "$cmd" in
    print)
        generate
        ;;
    write)
        mkdir -p fe
        tmp="$(mktemp "${DOCUMENT}.XXXXXX")"
        trap 'rm -f "$tmp"' EXIT
        generate >"$tmp"
        mv "$tmp" "$DOCUMENT"
        trap - EXIT
        echo "wrote $DOCUMENT"
        ;;
    check)
        if [ ! -f "$DOCUMENT" ]; then
            echo "$DOCUMENT is missing: run scripts/openapi.sh write and commit it" >&2
            exit 1
        fi
        tmp="$(mktemp)"
        trap 'rm -f "$tmp"' EXIT
        generate >"$tmp"
        if ! diff -u "$DOCUMENT" "$tmp"; then
            echo "$DOCUMENT is out of date: run scripts/openapi.sh write and commit it" >&2
            exit 1
        fi
        echo "$DOCUMENT is up to date"
        ;;
esac
