---
name: crate-openapi
description: Use when working on the rauction-openapi crate - the small binary that turns the API crate's OpenAPI annotations into a document, and its place in the dependency matrix.
paths:
  - "crates/openapi/**"
---

# crate-openapi (`rauction-openapi`)

A small binary that serializes the OpenAPI document of `rauction-api`. It may depend only on
`rauction-api` among internal crates (`crates/arch-tests/src/rules.rs`). It contains no routes and no
logic of its own.

## Rules

- The document is built from the `utoipa` annotations in the API crate; this crate only serializes it.
  Fix a wrong or missing entry in the API crate, not here.
- Generated files are never edited by hand.
- Output is deterministic (stable ordering, no timestamps), so regenerating a clean tree changes
  nothing.
- Lints and tests: `rust-foundations`. Tests run with `cargo test -p rauction-openapi`.
