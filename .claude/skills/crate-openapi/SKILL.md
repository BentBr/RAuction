---
name: crate-openapi
description: Use when working on the rauction-openapi crate - the binary that writes the OpenAPI document of the API for the frontend code generator, the rdt openapi and rdt openapi-check commands, and drift handling. Triggers - the frontend types are out of date, CI reports OpenAPI drift.
paths:
  - "crates/openapi/**"
---

# crate-openapi (`rauction-openapi`)

A small binary that prints the OpenAPI document of `rauction-api` so the frontend can generate its
types from it. It may depend only on `rauction-api` among internal crates
(`crates/arch-tests/src/rules.rs`). It contains no routes and no logic of its own.

## Rules

- The document is built from the `utoipa` annotations in the API crate; this crate only serializes it
  to stdout. Fix a wrong or missing entry in the API crate, not here.
- The generated JSON and the frontend types derived from it are never edited by hand.
- `rdt openapi` writes the document into the frontend directory; `rdt openapi-check` fails when the
  committed copy differs from what the current code produces. CI runs the check, so a route or type
  change ships together with the regenerated files.
- Output is deterministic (stable ordering, no timestamps or versions that change per build), so a
  clean tree stays clean after regeneration.

## How to test

`cargo test -p rauction-openapi` checks that the document builds, parses as JSON and lists the
expected paths and schemas. The drift check is `rdt openapi-check`; the frontend side is covered by
the `frontend-workflow` skill.

## Common mistakes

| Symptom | Fix |
|---|---|
| Frontend types out of date | `rdt openapi`, commit both generated files. |
| Drift failure on an unchanged route | A schema or doc comment changed; regenerate. |
| Route missing from the document | Add it to the API crate's OpenAPI aggregation. |
