---
name: crate-openapi
description: Use when working on the rauction-openapi crate - the small binary that prints the API crate's OpenAPI document - fe/openapi.json, scripts/openapi.sh, the drift check, and its place in the dependency matrix.
paths:
  - "crates/openapi/**"
---

# crate-openapi (`rauction-openapi`)

A small binary that prints the OpenAPI document of `rauction-api` (`rauction_api::openapi()`) as
pretty JSON on stdout. It may depend only on `rauction-api` among internal crates
(`crates/arch-tests/src/rules.rs`). It contains no routes and no logic of its own.

## Rules

- The document is built from the `utoipa` annotations in the API crate; this crate only serializes it.
  Fix a wrong or missing entry in the API crate, not here.
- `fe/openapi.json` is generated, never edited by hand: `rdt openapi` (`scripts/openapi.sh write`)
  rewrites it, `rdt openapi-check` (`scripts/openapi.sh check`, also the CI job `openapi`) fails on
  drift. Commit the regenerated file with the API change that caused it.
- Output is deterministic (stable ordering, no timestamps), so regenerating a clean tree changes
  nothing. `info.version` is the workspace version; release-please bumps it in `fe/openapi.json`
  together with `Cargo.toml`.
- Lints and tests: `rust-foundations`. The document's content is tested in `rauction-api`
  (`openapi_doc.rs`); this crate has nothing to test beyond running the script.
