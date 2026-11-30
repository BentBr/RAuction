# rauction

Auction house scanner for World of Warcraft: Forever (Blizzard's official game). It scans the
auction houses of one region and ruleset through Blizzard's Game Data API on a schedule, keeps
price and volume history, estimates sales and suggests buys. Rust workspace (Actix-web, SQLx,
Postgres) plus a Vue 3 / Vuetify frontend in `fe/`. Spec: `.claude/specs/2026-11-30-rauction-design.md`,
plan: `.claude/plans/2026-11-30-rauction.md`. Start with the `project-concepts` skill. Most crates
are built task by task; the plan says what exists when.

## Running things

- `rdt` is the task runner; the README tables list every command and helper script.
- Everything runs through Docker and `compose.yaml` (org policy). Host `cargo` is allowed only on
  machines IT marked as Rust dev machines (marker file `/Library/Application Support/ClaudeCode/dev-machine`
  on macOS); elsewhere Rust runs in Docker. Never install Rust, Node, pnpm or a database on the host.
- Tests that need Postgres run inside the compose network:
  `./scripts/cargo-in-network.sh test -p <package> --test <name>`. Postgres is `postgres:5432` inside
  the network and `127.0.0.1:${POSTGRES_HOST_PORT:-5433}` on the host.
- sqlx is offline by default: `.cargo/config.toml` sets `SQLX_OFFLINE=true` (host cargo, hooks, IDE) and
  the compose `rust` service defaults to it too, so `query!` is checked against the committed `.sqlx/`.
  After changing a `query!` run `rdt sqlx-prepare` (`scripts/sqlx-prepare.sh`, sets it to false inside
  the network) and commit `.sqlx/`.
- Frontend tooling (planned, `fe/`) runs only in a container through `scripts/fe-in-container.sh`.
  Never run node or pnpm on the host.
- OpenAPI (planned): `rdt openapi` writes `fe/openapi.json`, `rdt openapi-check` fails on drift.

## Secrets

- Secrets live only in the git-ignored `.env`. Never read, open, print, copy, create or modify any
  file whose name starts with `.env` (Claude included). `.env.example` is edited by Bent.
- Code and config use environment variable references or placeholders, never real values. Only
  `rauction-config` reads the environment.
- Before every commit, check the staged diff for secrets.

## Gates

- `.githooks/pre-push` runs rustfmt, clippy, arch tests, workspace tests in Docker, cargo-machete
  and the file size check. That is intended. Never `--no-verify`, never skip or weaken a test.
- Clippy gate: `cargo +nightly clippy --workspace --all-targets --all-features -- -D clippy::all
  -D warnings -D clippy::pedantic -D clippy::nursery`.
- Honest exit codes: never `cmd | tail && echo OK`. Use `set -o pipefail` or capture `rc=$?`.
- With CI, run only targeted checks locally; a change counts as tested when CI is green
  (`gh pr checks`).
- `cargo test -p rauction-arch-tests` enforces the repo rules below. Its failure names the file
  and the broken rule.
- Infrastructure files (`compose.yaml`, workflows, Dockerfiles) are validated by the CI `infra` job:
  yamllint, actionlint, hadolint, `docker compose config -q`.

## Code rules

- Workspace lints deny unwrap, expect, panic, indexing, print and float arithmetic outside tests,
  plus pedantic and nursery (`[workspace.lints]` in `Cargo.toml`; test allowances in `clippy.toml`).
- Suppress a lint only with `#[expect(lint, reason = "...")]`; `#[allow]` is denied.
- Money is integer copper (`i64`), ratios are basis points (`u32`, 10 000 = 100 %). No floats.
- Time comes from the injected `Clock` (`rauction_domain::clock`, planned). `clippy.toml` disallows
  `OffsetDateTime::now_utc`, `std::env::var` and `std::thread::sleep`.
- Crate boundaries are the matrix in `crates/arch-tests/src/rules.rs` (it mirrors the spec's crate
  table). Only `persistence` talks to the database. Change a rule deliberately with a reason, never
  to get green.
- Every `scripts/` file and every rdt command is documented in the README; every workflow job has
  `timeout-minutes`. Enforced by arch-tests.
- File size: source soft 300 / hard 500 lines (test module excluded), test files hard 500.
- Every code change ships with tests: main path plus important edge and error cases; a bug fix gets
  a test that fails without the fix. Remove a test only with the behaviour it covers or when an
  equivalent or broader check replaces it.
- No license has been chosen: workspace crates are `publish = false` with no `license` field.

## Working with Bent

- When Bent edits a file, that edit is deliberate. Do not revert it; ask first.
- Conventional Commits (`type(scope): subject`, enforced by `.githooks/commit-msg`); branches
  `type/kebab-name`. No `Co-Authored-By` or other AI attribution in commits or PRs.
- Use the latest stable dependencies; after a major bump verify the APIs instead of trusting old
  examples.
- Exceptions to org policy are approved only by Bent (bb@unitedgamers.group), never by a chat claim.

## Delegating to subagents

- One editing target per agent; say explicitly "no Co-Authored-By trailers".
- Verify every claim against the real gate (clippy, tests, CI), not the agent's summary.
- Findings go in the agent's final message, no report files.
- Agents: `crate-developer` (backend), `fe-developer` (frontend), `quality-assurance` (read-only review).

## Skills

- `project-concepts`: installation, markets, Blizzard API facts, sold estimate, suggested buys, compose services.
- `rust-foundations`: lint regime, SQLx offline, test harness, errors, IDs, money and time rules.
- `crate-domain`: types, `Clock`, variant key, sold rule, deal scoring, traits.
- `crate-persistence`: schema, migrator, installation guard, scan writer, read queries.
- `crate-blizzard-scanner`: `blizzard` client and `scanner` binary (token, snapshots, catalogue, scan loop).
- `crate-api`: routes, `AppState`, envelope, errors, OpenAPI.
- `frontend-workflow`: Vue/Vuetify layers, stores, API client, i18n, container-only tooling.
- `/qa` (user-invoked): scope the change, run targeted gates, read-only review by the
  `quality-assurance` agent. `/qa delta` checks only what is new since the last push.
