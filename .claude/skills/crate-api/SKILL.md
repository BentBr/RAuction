---
name: crate-api
description: Use when working on the rauction-api crate - the read-only actix-web HTTP API under /api/v1 - its place in the dependency matrix, the handler, error and time rules, and how its tests run.
paths:
  - "crates/api/**"
---

# crate-api (`rauction-api`)

The read-only actix-web server under `/api/v1`, with no authentication: the stack binds to localhost
and sits behind a reverse proxy. It may depend on `config`, `domain` and `persistence`; never on
`sqlx` (`crates/arch-tests/src/rules.rs`). Domain terms: `project-concepts`; lints and tests:
`rust-foundations`.

## Rules

- A handler returns `Result<ApiResponse<T>, ApiError>`, stays thin, and calls persistence read queries
  and `domain::deals::{score, rank}`. No SQL and no business rules inline.
- Success goes through one `ApiResponse` envelope, errors through one `ApiError`, each crate error
  mapped in a single `impl From`. Only the response module builds `HttpResponse`.
- Bad input is 400; an unknown house is 404 with the error shape.
- Time comes from an injected `Clock`, never the wall clock. Money stays copper and ratios stay basis
  points in the wire types. Sold figures are estimates and named so in DTOs and docs.
- Deal defaults come from `DealSettings` in `rauction-config`, not from constants.
- Actix traps: two `web::scope("/api/v1")` on one `App` shadow each other (nest empty-path
  sub-scopes); do not hold an extra `HttpRequest` clone across `svc.call(req)`.

## How to test

Handler tests with a per-test Postgres database (same harness as persistence) and a `FixedClock`:
`./scripts/cargo-in-network.sh test -p rauction-api`.
