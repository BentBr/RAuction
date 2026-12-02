---
name: crate-arch-tests
description: Use when a cargo test -p rauction-arch-tests failure appears, or when adding or changing a repository rule - the crate dependency matrix, SQL only in persistence, workflow timeouts, README coverage of scripts and rdt commands, one skill per crate, and paths quoted in skills existing. Symptoms - an arch test names a file and a broken rule, a new crate or script needs registering.
paths:
  - "crates/arch-tests/**"
---

# crate-arch-tests (`rauction-arch-tests`)

Repository rules enforced as tests. Each module in `crates/arch-tests/src/` holds pure checker
functions that take repo content and return `Violation`s (`file`, `detail`); the integration tests in
`crates/arch-tests/tests/` run them against the real repository. `cargo test -p rauction-arch-tests`
(pre-push) and `cargo test --workspace` (CI) therefore enforce them. The crate depends on no internal crate and is excluded from coverage.

## Rules and where they live

| Rule | Checker | Real-repo test |
|---|---|---|
| Crate dependency matrix: internal crates and forbidden external groups per crate | `src/deps.rs` with the data in `src/rules.rs` | `crates/arch-tests/tests/dependency_rules.rs` |
| SQL and `sqlx` only in `persistence` (the migrator and this crate are excluded) | `src/sql.rs` | `crates/arch-tests/tests/sql_in_persistence.rs` |
| Every workflow job has a `timeout-minutes` of at most 60 | `src/workflows.rs` | `crates/arch-tests/tests/workflow_timeouts.rs` |
| Every action in `.github/workflows` and `.github/actions` is pinned by commit SHA, every `cargo install` in them names `--version`, and the Rust toolchain comes from the one `RUST_TOOLCHAIN` variable that equals the channel of `rust-toolchain.toml` | `src/pins.rs` | `crates/arch-tests/tests/workflow_pins.rs` |
| Every file in `scripts/` and every rdt command is documented in the README | `src/docs.rs` | `crates/arch-tests/tests/docs_coverage.rs` |
| Every `crates/<dir>` has a `crate-<dir>` skill; paths quoted in skills, agents and `CLAUDE.md` exist | `src/skills.rs` | `crates/arch-tests/tests/skill_refs.rs` |
| Every workspace package has a `Cargo.lock` version entry in `release-please-config.json` (the images build with `--locked`) | `src/release.rs` | `crates/arch-tests/tests/release_lock.rs` |

`src/repo.rs` finds the repository root and the workspace packages through `cargo_metadata`;
`src/violation.rs` holds `Violation` and `report`.

## Rules for changing rules

- A failure is fixed in the code or documentation it names, not by editing the rule. Change a rule
  only deliberately, with a stated reason in the commit message.
- The dependency matrix may list a crate before it exists. A new crate gets its row in
  `src/rules.rs`, a `crate-<name>` skill and a place in the `CLAUDE.md` skills list in the same change.
- A new file in `scripts/` or a new rdt command gets a README row in the same change.
- In skills, agents and `CLAUDE.md`, a path in backticks must exist (a `:<line>` suffix is ignored;
  spans with placeholders, globs or spaces are skipped). Do not quote a path that is not in the tree;
  describe it in words instead.
- Each checker has unit tests for the violation case and the clean case, with temp directories
  under `std::env::temp_dir()`.

## How to test

`cargo test -p rauction-arch-tests` needs no Docker or database. Failures print one line per
violation: the file and what is wrong.

## Common mistakes

| Symptom | Fix |
|---|---|
| "no skill" for a crate directory | Add the skill for the new crate directory. |
| "referenced path ... does not exist" | The path in a skill moved or never existed; fix the text. |
| "must not depend on internal crate" | Respect the matrix; move the code to the right crate. |
| Undocumented script or rdt command | Add its row to the README tables. |
