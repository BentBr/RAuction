---
name: crate-migrator
description: Use when working on the rauction-migrator crate or the SQL migrations - how migrations are applied (sqlx::migrate!, rdt migrate, the compose migrator service, the CI test job), the additive-only rule, adding a migration, and the one allowed sqlx dependency outside persistence.
paths:
  - "crates/migrator/**"
  - "migrations/**"
  - ".docker/migrator.Dockerfile"
---

# crate-migrator (`rauction-migrator`)

A one-shot binary that applies `migrations/` to the database in `DATABASE_URL` and exits. Schema and
query rules: `crate-persistence`; tooling: `rust-foundations`.

## What it is

- `crates/migrator/src/main.rs`: reads `DatabaseSettings` from `rauction-config`, connects with
  `rauction_persistence::connect`, runs the embedded `sqlx::migrate!("../../migrations")`, logs how many
  migrations exist and exits 0. Any error exits non-zero with context.
- It may depend on `config` and `persistence`. It is the one documented exception to "only
  persistence depends on sqlx" in `crates/arch-tests/src/rules.rs`, because `migrate!` needs it.
- Image: `.docker/migrator.Dockerfile`. Compose service `migrator` runs once (`restart: "no"`) after
  Postgres is healthy; the scanner waits for it to complete.

## Running

- `rdt migrate` (`docker compose run --rm migrator`) applies pending migrations to the compose database.
- CI applies them with `cargo run -p rauction-migrator` against its Postgres service before the tests.
- The production stack runs the published `rauction-migrator` image once before the scanner and the API.
- Persistence tests migrate their own throwaway databases with the same directory.

## Rules for migrations

- Files in `migrations/` are numbered `NNNN_name.sql`, applied in order. Existing files are never
  edited once merged; a change is a new file. Migrations are additive.
- Timestamps are `timestamptz`, prices `bigint` copper, ratios basis points as integers.
- After adding a migration that changes a query's tables, run `rdt sqlx-prepare` and commit `.sqlx/`.
- The migrator embeds the directory at compile time: rebuild after adding a file
  (`docker compose build migrator`).

## How to test

The binary itself is a thin wrapper; the migrations are exercised by every persistence test, which
migrates a fresh database. Verify a new migration with
`./scripts/cargo-in-network.sh test -p rauction-persistence` and `rdt migrate` on a dev database.

## Common mistakes

| Symptom | Fix |
|---|---|
| New migration not applied in the container | Rebuild the migrator image. |
| Checksum mismatch | An applied migration was edited; revert it and add a new file. |
| sqlx drift in CI | `rdt sqlx-prepare`, commit `.sqlx/`. |
