---
name: rust-foundations
description: Use when writing, building, testing or debugging any Rust crate in RAuction - the strict clippy regime (no unwrap, expect, panic, print, indexing, float arithmetic), money as copper and ratios as basis points, the injected Clock, SQLx offline cache, the Postgres test harness and scripts/cargo-in-network.sh, error and ID conventions, lockfile discipline, and the arch-tests repo rules. Load before touching code under crates/.
paths:
  - "crates/**"
  - "Cargo.toml"
  - "clippy.toml"
---

# Rust foundations (RAuction workspace)

Cross-cutting backend conventions. For one crate's internals also load its `crate-*` skill; for the
domain see `project-concepts`. Method: superpowers:systematic-debugging for bugs,
superpowers:test-driven-development for new code.

## The strict gate

Edition 2024, nightly toolchain pinned in `rust-toolchain.toml`. Workspace lints in the root
`Cargo.toml` are not advisory:

- `unsafe_code` forbidden; clippy `pedantic` and `nursery` at deny, plus `unwrap_used`, `expect_used`,
  `panic`, `todo`, `dbg_macro`, `print_stdout`, `print_stderr`, `indexing_slicing`, `float_arithmetic`,
  `arithmetic_side_effects`, `as_conversions`, `str_to_string`, `clone_on_ref_ptr`,
  `missing_assert_message`, `allow_attributes`.
- Use `?` and typed errors, `.get(i)`, `tracing` macros, `checked_*` / `saturating_*`,
  `From` / `TryFrom` instead of `as`, `Arc::clone(&x)`, `to_owned()`.
- Fix the finding. `#[allow]` is denied. When a lint truly does not fit use
  `#[expect(lint, reason = "...")]` (it errors once it stops firing). Structural causes get one
  module-level `#![expect]`.
- Tests may unwrap, expect, index, panic and print: `clippy.toml` sets the `allow-*-in-tests`
  options. Shared helpers under `tests/common` need a module-level `#![expect]`. Every assert needs a
  message (`missing_assert_message`).
- The exact gate: `cargo clippy --workspace --all-targets --all-features -- -D clippy::all
  -D warnings -D clippy::pedantic -D clippy::nursery` (also inside `rdt lint`).
- File size: source soft 300 / hard 500 lines (the `#[cfg(test)]` block is excluded); test files hard
  500. `scripts/check-file-size.sh`.

## Repo rules (`crates/arch-tests`)

`cargo test -p rauction-arch-tests` checks: the crate dependency matrix (`src/rules.rs`), SQL and
`sqlx` only in `crates/persistence` (migrator excepted for `sqlx::migrate!`), `persistence` not
re-exporting sqlx, `timeout-minutes` on every workflow job, README coverage of every `scripts/` file
and rdt command, a `crate-<dir>` skill for every crate directory, and quoted paths in skills existing.
A rule may name a crate that does not exist yet; an edge the rule forbids fails.
Fix the code or change the rule deliberately with a reason, never to get green.

## Crate direction

`config` and `domain` depend on no internal crate. `persistence` and `blizzard` depend on `domain`.
`scanner` on `config`, `domain`, `persistence`, `blizzard`. `api` on `config`, `domain`,
`persistence`. `migrator` on `config`, `persistence`. `openapi` on `api`. Pure logic and traits live in
`domain`; I/O sits behind a trait and is injected as `Arc<dyn Trait>`. No global mutable state.

## Money, ratios, time, config

- Money is `Copper(i64)`; ratios are `Bps` (`u32`, at most 10 000). Rounding floors, overflow is
  checked and returns `None` or an error. No floats anywhere.
- Time only through the `Clock` trait (`SystemClock`, `FixedClock` for tests). Repository methods take
  `now` as a parameter instead of SQL `now()`. `clippy.toml` disallows `OffsetDateTime::now_utc`,
  `std::env::var`, `std::env::var_os` and `std::thread::sleep`; a legitimate site carries
  `#[expect(clippy::disallowed_methods, reason = "...")]`.
- Environment variables are read only in `rauction-config` (`from_env`, `from_map` for tests).
  `BlizzardSettings` prints the secret as `"***"` in `Debug`; secrets never appear in logs or errors.

## Errors and IDs

- Each crate owns a `thiserror` enum at its boundary; no `anyhow` and no `Other(String)` at a public
  trait boundary. `anyhow::Context` only in binary entry points.
- IDs are newtypes (`HouseId`, `ItemId`, `AuctionId`, `ScanId`); pass the newtype, not a bare integer.
- Exhaustive `match`, no catch-all `_` that hides a new variant. Validate at the edge, fail loud at
  startup.

## Enums and their text

- One definition per fixed value set and layer: the domain enum is what persistence stores and
  what the API serves (`rauction-domain`'s optional `openapi` feature derives the schema). No
  mirror enum with a mapper; only API concepts (sort columns, health status, error code) are
  enums of the api crate.
- One spelling: `#[serde(rename_all = "snake_case")]` on every enum, never `lowercase`. Values
  Blizzard owns keep Blizzard's `UPPER_SNAKE` (`TimeLeft` as `SCREAMING_SNAKE_CASE`, the item
  quality text).
- A stored or served enum has `as_str` (one text per member), `ALL` (every member) and, when it
  is read back, `FromStr` looking the text up in `ALL` (`rauction_domain::text_set::member`).
  Unknown text is an error, never a default. Where an enum has both serde and `as_str`, the test
  in `crates/domain/src/text_set.rs` asserts they agree for every `ALL` member.
- Guards against drift: `crates/persistence/tests/enum_constraints.rs` (CHECK constraints equal
  the enums) and `crates/api/tests/openapi_enums.rs` (OpenAPI enum schemas equal the enums).
  Stored and wire texts change only with a migration and a contract change.

## SQLx offline cache

- `query!` / `query_as!` only, checked at compile time against the committed `.sqlx/`.
- After adding or changing a query run `rdt sqlx-prepare` (`cargo sqlx prepare --workspace`) against a
  migrated database and commit the `.sqlx/` diff with the change (`scripts/sqlx-prepare.sh` migrates
  first and runs inside the network). Offline is the default everywhere: `.cargo/config.toml` sets
  `SQLX_OFFLINE=true` for host cargo and the compose `rust` service defaults to it; only
  `sqlx-prepare.sh` sets it to `false`. An explicit environment value wins over `[env]`.
- Migrations live in `migrations/`, additive and numbered.

## Testing

- Integration tests are `crates/<crate>/tests/*.rs`. Tests that need Postgres run in the compose
  network: `./scripts/cargo-in-network.sh test -p rauction-<crate> --test <file>`. The wrapper adds
  `-T` when stdin is not a TTY (hooks, CI). Each persistence test creates its own database and drops
  it at the end.
- The Blizzard client is tested against a local wiremock server with trimmed fixtures; the scanner
  against a fake `AuctionSource` and a `FixedClock`.
- Run all: `cargo test --workspace` (`rdt test` runs it in the network). One file with output:
  `-- --nocapture`. With CI, run only targeted tests locally.
- Changing a `Cargo.toml` dependency section: commit the `Cargo.lock` diff with it.

## Common mistakes

| Symptom | Fix |
|---|---|
| clippy fails on unwrap, expect, index, `as` | Rewrite with `?`, `.get()`, `From` / `TryFrom`; do not `#[allow]`. |
| `query!` fails with a database lookup error on the host | Offline is the default via `.cargo/config.toml`; check `SQLX_OFFLINE` is not set to `false` in your shell. |
| Query change fails CI with sqlx drift | Run `rdt sqlx-prepare`, commit `.sqlx/`. |
| `docker compose run` fails to attach in a hook | Use `./scripts/cargo-in-network.sh` (adds `-T`). |
| arch-tests: "must not depend on internal crate" | Respect the matrix; move the code to the right crate. |
