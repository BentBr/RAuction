#!/usr/bin/env bash
# Regenerate the bundled table of variant names (`crates/domain/data/variant_names.tsv`).
#
# Downloads three game client data tables as CSV from wago.tools for one game build and keeps what
# the app needs: per bonus list id the suffix name and stat ids, per content tuning id the scaled
# level. Rows whose suffix is exactly "Test" are developer rows of the game data and are dropped.
# Everything runs through the compose tooling services `variant-names-download` (curl) and
# `variant-names` (Python, no network); nothing is installed on the host and the requests carry no
# project details. The output is sorted and stable: a run for the same build over unchanged tables
# leaves the file untouched, generation date included.
#
# Usage:
#   scripts/variant-names.sh [BUILD]   # default build below, for example 1.60.1.71139
set -euo pipefail

cd "$(dirname "$0")/.."

DEFAULT_BUILD="1.60.1.71139"
TABLES=(ItemBonus ItemNameDescription ContentTuning)
build="${1:-$DEFAULT_BUILD}"

if ! [[ "$build" =~ ^[0-9]+(\.[0-9]+){3}$ ]]; then
    echo "usage: $0 [BUILD]   (a game build such as $DEFAULT_BUILD)" >&2
    exit 1
fi

mkdir -p crates/domain/data
# The converter mounts the output file itself, so it has to exist.
touch crates/domain/data/variant_names.tsv
downloads="$(mktemp -d)"
trap 'rm -rf "$downloads"' EXIT
user="$(id -u):$(id -g)"
generated="$(date -u +%F)"
export VARIANT_NAMES_DOWNLOADS="$downloads"
export VARIANT_NAMES_USER="$user"
export VARIANT_NAMES_BUILD="$build"
export VARIANT_NAMES_GENERATED="$generated"

for name in "${TABLES[@]}"; do
    docker compose --profile tools run --rm --no-deps -T variant-names-download \
        --fail --silent --show-error --max-time 120 \
        --output "/in/$name.csv" "https://wago.tools/db2/$name/csv?build=$build"
done

docker compose --profile tools run --rm --no-deps -T variant-names <<'PY'
import csv
import io
import os
import re

BUILD = os.environ["BUILD"]
GENERATED = os.environ["GENERATED"]
TARGET = "/out/variant_names.tsv"
STAT, NAME = "2", "5"


def table(name):
    with open(f"/in/{name}.csv", encoding="utf-8") as handle:
        text = handle.read()
    rows = list(csv.DictReader(io.StringIO(text)))
    if not rows:
        raise SystemExit(f"{name}: no rows for build {BUILD}")
    return rows


def clean(text):
    return re.sub(r"[\t\r\n]+", " ", text).strip()


names = {row["ID"]: clean(row["Description_lang"]) for row in table("ItemNameDescription")}

bonus = {}
for row in sorted(
    table("ItemBonus"),
    key=lambda r: (int(r["ParentItemBonusListID"]), int(r["OrderIndex"]), int(r["ID"])),
):
    entry = bonus.setdefault(int(row["ParentItemBonusListID"]), {"name": "", "stats": []})
    if row["Type"] == NAME and not entry["name"]:
        entry["name"] = names.get(row["Value_0"], "")
    elif row["Type"] == STAT and row["Value_0"] not in entry["stats"]:
        entry["stats"].append(row["Value_0"])

lines = []
for ident in sorted(bonus):
    entry = bonus[ident]
    if entry["name"] == "Test":
        continue
    if entry["name"] or entry["stats"]:
        lines.append(f"bonus\t{ident}\t{entry['name']}\t{','.join(entry['stats'])}")
for row in sorted(table("ContentTuning"), key=lambda r: int(r["ID"])):
    low, high = int(row["MinLevelSquish"]), int(row["MaxLevelSquish"])
    if low == high and low > 0:
        lines.append(f"tuning\t{int(row['ID'])}\t{low}")

previous = ""
if os.path.exists(TARGET):
    with open(TARGET, encoding="utf-8") as handle:
        previous = handle.read()
body = "".join(line + "\n" for line in lines)
date = GENERATED
if previous.endswith(body) and f"# Build: {BUILD}\n" in previous:
    kept = re.search(r"^# Generated: (\S+)$", previous, re.MULTILINE)
    if kept:
        date = kept.group(1)

header = (
    "# Variant names for the auction variant keys, from the game client data tables\n"
    "# ItemBonus, ItemNameDescription and ContentTuning as published by wago.tools.\n"
    "# Game data owned by Blizzard Entertainment; English names.\n"
    f"# Build: {BUILD}\n"
    f"# Generated: {date}\n"
    "# Regenerate with scripts/variant-names.sh; do not edit by hand.\n"
    "# bonus <TAB> bonus list id <TAB> suffix name <TAB> stat ids, comma separated\n"
    "# tuning <TAB> content tuning id <TAB> scaled level\n"
)
with open(TARGET, "w", encoding="utf-8", newline="\n") as handle:
    handle.write(header + body)
print(f"wrote {TARGET}: {len(lines)} rows for build {BUILD}")
PY
