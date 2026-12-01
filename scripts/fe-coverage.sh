#!/usr/bin/env bash
# Frontend coverage wrapper. The threshold itself (90 percent for lines, statements, functions
# and branches) is configured in fe/vitest.config.ts and enforced by vitest; this script is the
# single entry point for CI and local runs.
#
# Usage:
#   scripts/fe-coverage.sh run      # run vitest with coverage, fail below the threshold
#   scripts/fe-coverage.sh badge    # print the badge JSON from fe/coverage/coverage-summary.json
set -euo pipefail

cd "$(dirname "$0")/.."

cmd="${1:-help}"

case "$cmd" in
    run)
        ./scripts/fe-in-container.sh coverage
        ;;
    badge)
        summary="fe/coverage/coverage-summary.json"
        if [ ! -f "$summary" ]; then
            echo "$summary is missing: run scripts/fe-coverage.sh run first" >&2
            exit 1
        fi
        pct="$(jq -r '.total.lines.pct | tostring | .[0:5]' "$summary")"
        color="$(awk -v p="$pct" 'BEGIN{
            if (p+0 >= 90) print "brightgreen";
            else if (p+0 >= 80) print "green";
            else if (p+0 >= 70) print "yellowgreen";
            else if (p+0 >= 60) print "yellow";
            else if (p+0 >= 50) print "orange";
            else print "red";
        }')"
        printf '{"schemaVersion":1,"label":"FE coverage","message":"%s%%","color":"%s"}\n' "$pct" "$color"
        ;;
    *)
        echo "usage: $0 {run|badge}" >&2
        exit 1
        ;;
esac
