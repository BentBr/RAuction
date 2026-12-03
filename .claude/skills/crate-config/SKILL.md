---
name: crate-config
description: Use when touching the rauction-config crate - the typed settings structs (DatabaseSettings, BlizzardSettings, InstallationSettings, ScanSettings, DealSettings, ApiSettings), their environment variable names and defaults, the validation rules, ConfigError, and adding a new variable. Symptoms - a setting is missing or invalid at startup, a new variable must reach a binary, the README Configuration table drifted.
paths:
  - "crates/config/**"
---

# crate-config (`rauction-config`)

The only crate that reads the process environment. Everything else receives typed settings. It
depends on no internal crate and on no HTTP, database or OpenAPI crate (`crates/arch-tests/src/rules.rs`).
Domain terms: `project-concepts`; lints and tests: `rust-foundations`.

## Structure

| File | Content |
|---|---|
| `crates/config/src/common.rs` | `ConfigError` (`Env`, `Validation`), `BPS_MAX` (10 000), `DatabaseSettings` (`DATABASE_URL`), the shared `envy` loaders and `require_positive` / `require_bps`. |
| `crates/config/src/blizzard.rs` | `BlizzardSettings`: `BNET_CLIENT_ID`, `BNET_CLIENT_SECRET` (both required), OAuth and API URLs, region, both namespaces, `BNET_NAMESPACE_ITEM_FALLBACK` (static namespace asked for an item the main one lacks, default `static-classic1x-eu`, empty disables), locale, `BNET_RULESET_ID`. |
| `crates/config/src/scan.rs` | `ScanSettings`: interval, expected period, hot window, retry, item lookups per second (1 to 1000; counts items, a fallback lookup is a second request), `ITEM_FALLBACK_RECHECK_DAYS` (default 30, above 0: age after which a fallback-named item is looked up again), `ITEM_TOOLTIP_RECHECK_DAYS` (default 90, above 0: age after which a Forever-sourced tooltip is fetched again; Classic-sourced ones follow the fallback period), four retention windows (each above 0; item statistics default 8 and at least 8 because the week history reads 7 days plus today; `RETENTION_ITEM_DAILY_DAYS` default 400, at least 31 because deal windows reach 30 days, and it caps the `all` history range; scans at least as long as item statistics because statistics rows belong to a scan and are removed with it once the scan expires, so a shorter scans window would shorten the statistics window). |
| `crates/config/src/deals.rs` | `DealSettings`: window days and minimum days (each 1 to 30, minimum at most the window), minimum sold per day, discount, share and auction house cut in basis points: `AH_CUT_BPS` (default 500, Alliance, Horde and a market without a faction) and `AH_CUT_NEUTRAL_BPS` (default 1500, the neutral houses), both validated 0 to 10 000; and the deposit rate (share of a posting's vendor value paid when posting): `AH_DEPOSIT_BPS` (default 2000, Alliance, Horde and a market without a faction) and `AH_DEPOSIT_NEUTRAL_BPS` (default 10 000, the neutral houses), both validated 0 to 30 000 because a 24 hour neutral auction costs 300 %; the defaults are an 8 hour auction. The rates are measured from player data, not published by Blizzard. |
| `crates/config/src/installation.rs` | `InstallationSettings`: `BNET_REGION` and `BNET_HOUSE_SETS` without any credential, for binaries that check the installation or need the rulesets but do not call Blizzard (the API); the scanner reads it too. |
| `crates/config/src/house_sets.rs` | `HouseSetting` (key, alliance, horde, neutral house IDs) and `parse_house_sets` for `key:a,h,n;...`: keys lowercase `[a-z0-9-]+` and unique, exactly three positive IDs per key, no ID twice; an empty `BNET_HOUSE_SETS` means the default five sets, Hardcore last (`DEFAULT_HOUSE_SETS`). |
| `crates/config/src/api.rs` | `ApiSettings`: `API_BIND`, `API_DB_STATEMENT_TIMEOUT_MS` (default 5000, 1 to 600000), `SCAN_INTERVAL_SECONDS` (default 600, above 0; the scanner's own variable, used by the health endpoint to call the scanner dead after twice this long), `SCAN_EXPECTED_PERIOD_SECONDS` (default 3600, above 0; the scanner's own variable, added to the last publication for `next_expected_at`) and `API_CORS_ORIGINS` (comma separated, empty allows none; each entry must be `http(s)://host[:port]`, no wildcard or path; `cors_origin_list()`). |

Each struct has `from_env()` (process environment) and `from_map(&HashMap)` (used by tests, so no test
touches the real environment).

## Rules

- Each field names its variable with `#[serde(rename = "lowercase_name")]` (envy lowercases keys) and
  carries its default through a `default_*` function. A field without a default is required.
- Validation lives in `from_env` / `from_map`: positive durations, ratios at most `BPS_MAX`, and the
  scan cadence ordering (window below the period, retry at most the interval).
- Secrets (`BNET_CLIENT_SECRET`, the database URL) are never printed: `Debug` is hand written and masks
  them. Keep that when adding a secret field.
- A new variable needs: the field with its default, validation, tests for default, override and error,
  a row in the README Configuration table, and an entry in `.env.example` (edited by Bent, not by
  Claude).
- `clippy.toml` disallows `std::env::var` everywhere else; read configuration only here.

## How to test

Unit tests inline, no Docker: `cargo test -p rauction-config`. Build the input with a map, for example
`from_map(&test_map(&[("BNET_CLIENT_ID", "x")]))`. Cover the default, an override, a missing required
value, an unparsable number and each validation error.

## Common mistakes

| Symptom | Fix |
|---|---|
| New variable ignored | The `rename` must be the lowercase variable name. |
| Secret in a log line | Do not derive `Debug` on a struct holding a secret. |
| Test reads the real environment | Use `from_map`. |
