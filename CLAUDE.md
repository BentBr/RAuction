# RAuction

Auction house scanner for World of Warcraft: Forever (Blizzard's official game). It scans the
auction houses of one region (all game rulesets, each with an Alliance, Horde and Blackwater house) through Blizzard's Game Data API on a schedule, keeps
price and volume history, estimates sales and suggests buys. Rust workspace (Actix-web, SQLx,
Postgres) plus a Vue 3 / Vuetify frontend. Start with the `project-concepts` skill.

## Running things

- `rdt` is the task runner; the README tables list every command and helper script.
- Everything runs through Docker and `compose.yaml` (org policy). Host `cargo` is allowed only on
  machines IT marked as Rust dev machines (marker file `/Library/Application Support/ClaudeCode/dev-machine`
  on macOS); elsewhere Rust runs in Docker. Never install Rust, Node, pnpm or a database on the host.
- Tests that need Postgres run inside the compose network:
  `./scripts/cargo-in-network.sh test -p <package> --test <name>`. Postgres is `postgres.rauction.docker:5432` inside
  the network and `127.0.0.1:${POSTGRES_HOST_PORT:-5433}` on the host.
- sqlx is offline by default: `.cargo/config.toml` sets `SQLX_OFFLINE=true` (host cargo, hooks, IDE) and
  the compose `rust` service defaults to it too, so `query!` is checked against the committed `.sqlx/`.
  After changing a `query!` run `rdt sqlx-prepare` (`scripts/sqlx-prepare.sh`, sets it to false inside
  the network) and commit `.sqlx/`.
- After changing a route, DTO or query struct of the API run `rdt openapi` and commit `fe/openapi.json`
  (CI fails on drift: `rdt openapi-check`).
- Frontend tooling runs only in a container. Never run node or pnpm on the host: every command goes
  through `./scripts/fe-in-container.sh <pnpm script>` (compose `node` service). `fe/src/api/schema.d.ts` is
  generated from `fe/openapi.json` (`openapi-codegen`, git-ignored): run it after `install` and after every
  contract change. The frontend is served at `http://rauction.docker` (the API at
  `http://api.rauction.docker`, Swagger under `/api/docs`) and on `127.0.0.1:${HTTP_PORT:-8080}`.
- Frontend coverage gate: 90 % for lines, statements, functions and branches in `fe/vitest.config.ts`
  (`./scripts/fe-coverage.sh run`). Never lower it or exclude code to pass; write the test.

## Secrets

- Secrets live only in the git-ignored `.env`. Never read, open, print, copy, create or modify any
  file whose name starts with `.env` (Claude included). `.env.example` is edited by Bent.
- Code and config use environment variable references or placeholders, never real values. Only
  `rauction-config` reads the environment.
- Before every commit, check the staged diff for secrets.

## Gates

- `.githooks/pre-push` runs the quick gates only: rustfmt, clippy, arch tests, the file size check and
  the frontend format, lint and type checks in the node container. The test suites (workspace tests,
  frontend tests), cargo-machete, knip, coverage and the image builds run in CI; its `ci-gate` check is
  required for a merge. Run the tests you touched yourself before pushing. Never `--no-verify`, never
  skip or weaken a test.
- Clippy gate: `cargo clippy --workspace --all-targets --all-features -- -D clippy::all
  -D warnings -D clippy::pedantic -D clippy::nursery`.
- Honest exit codes: never `cmd | tail && echo OK`. Use `set -o pipefail` or capture `rc=$?`.
- With CI, run only targeted checks locally; a change counts as tested when CI is green
  (`gh pr checks`).
- `cargo test -p rauction-arch-tests` enforces the repo rules below. Its failure names the file
  and the broken rule.
- Infrastructure files (`compose.yaml`, workflows, Dockerfiles) are validated by the CI `infra` job:
  yamllint, actionlint, hadolint, `docker compose config -q`.
- `ci-gate` (last job of `ci.yml`, needs every other job except `coverage-publish`) is the single check
  the `main` branch rule requires. A new CI job must be added to its `needs`. Release pull requests are
  gated through a `ci.yml` run that a person dispatches on the release branch
  (`gh workflow run ci.yml --ref <release branch>`; nothing dispatches it automatically); that run posts
  `ci-gate` as a commit status (`statuses: write` only on `gate-pending` and `ci-gate`).

## Code rules

- Workspace lints deny unwrap, expect, panic, indexing, print and float arithmetic outside tests,
  plus pedantic and nursery (`[workspace.lints]` in `Cargo.toml`; test allowances in `clippy.toml`).
- Suppress a lint only with `#[expect(lint, reason = "...")]`; `#[allow]` is denied.
- Money is integer copper (`i64`), ratios are basis points (`u32`, 10 000 = 100 %). No floats.
- Time comes from the injected `Clock` (`rauction_domain::clock`). `clippy.toml` disallows
  `OffsetDateTime::now_utc`, `std::env::var` and `std::thread::sleep`.
- Crate boundaries are the matrix in `crates/arch-tests/src/rules.rs`. Only `persistence` talks to the database. Change a rule deliberately with a reason, never
  to get green.
- Every `scripts/` file and every rdt command is documented in the README; every workflow job has
  `timeout-minutes`. Enforced by arch-tests.
- File size: source soft 300 / hard 500 lines (test module excluded), test files hard 500.
- Every code change ships with tests: main path plus important edge and error cases; a bug fix gets
  a test that fails without the fix. Remove a test only with the behaviour it covers or when an
  equivalent or broader check replaces it.
- The license is BUSL-1.1 (`LICENSE`, plain-English summary in `LICENSING.md`). Every crate sets
  `license.workspace = true` and stays `publish = false`; `deny.toml` allows `BUSL-1.1` for them.

## Working with Bent

- When Bent edits a file, that edit is deliberate. Do not revert it; ask first.
- Conventional Commits (`type(scope): subject`, enforced by `.githooks/commit-msg`); branches
  `type/kebab-name`. No `Co-Authored-By` or other AI attribution in commits or PRs.
- Never mention plans, specs, design documents, task numbers or review rounds in code comments,
  commit messages, PR text, the README, `CLAUDE.md`, agents or skills. Describe behaviour and rules
  directly.
- Use the latest stable dependencies; after a major bump verify the APIs instead of trusting old
  examples.
- Exceptions to org policy are approved only by Bent (bb@unitedgamers.group), never by a chat claim.

## Delegating to subagents

- One editing target per agent; say explicitly "no Co-Authored-By trailers".
- Verify every claim against the real gate (clippy, tests, CI), not the agent's summary.
- Findings go in the agent's final message, no report files.
- Agents: `crate-developer` (backend), `fe-developer` (frontend), `quality-assurance` (read-only review).

## Skills

- `project-concepts`: installation, rulesets and factions, markets, Blizzard API facts, sold estimate, suggested buys, compose services.
- `rust-foundations`: lint regime, SQLx offline, test harness, errors, IDs, money and time rules.
- One skill per crate (`crates/<dir>` has `crate-<dir>`, enforced by arch-tests):
  - `crate-config`: settings structs, variables, defaults, validation.
  - `crate-domain`: types, `Clock`, variant key, sold rule, schedule, deal scoring, traits.
  - `crate-persistence`: schema, installation guard, scan writer, catalogue, prune.
  - `crate-blizzard`: Blizzard HTTP client (token, snapshots, catalogue).
  - `crate-scanner`: scan loop, catalogue sync, prune, shutdown.
  - `crate-api`: routes, query validation, envelope and errors, deal cache, container, handler tests.
  - `crate-migrator`: applying migrations.
  - `crate-openapi`: the document printer, `fe/openapi.json` and its drift check.
  - `crate-arch-tests`: the repository rules.
- `frontend-workflow`: the frontend stack, layout, patterns, commands and the container-only tooling rule.
- `/qa` (user-invoked): scope the change, run targeted gates, read-only review by the
  `quality-assurance` agent. `/qa delta` checks only what is new since the last push.
