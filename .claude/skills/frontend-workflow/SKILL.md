---
name: frontend-workflow
description: Use when working on the rauction frontend (Vue 3 / Vuetify, strict TypeScript) - the container-only tooling rule (never run pnpm or node on the host), and the conventions for money display, estimated sold figures, i18n and URL-driven filters.
paths:
  - "fe/**"
---

# Frontend workflow (Vue 3 + Vuetify + strict TS)

Domain terms: `project-concepts`. Method: superpowers:systematic-debugging,
superpowers:test-driven-development.

## Container-only tooling (non-negotiable)

There is no host Node or pnpm (org policy). Every frontend command runs in the compose `node` service
(profile `tools`, pinned Node image, `node_modules` and the pnpm store in named volumes) through
`./scripts/fe-in-container.sh <pnpm script>`; never `pnpm`, `node`, `npx` or `vite` on the host.

| Command | Use |
|---|---|
| `./scripts/fe-in-container.sh install` | Install dependencies (`--frozen-lockfile` in CI) |
| `./scripts/fe-in-container.sh openapi-codegen` | Generate `src/api/schema.d.ts` from `fe/openapi.json` (git-ignored; rerun after every contract change) |
| `... test`, `... coverage` | vitest; coverage enforces 90 % for lines, statements, functions and branches |
| `... format:check`, `lint`, `knip`, `typecheck`, `build` | The other gates (`rdt fe-lint`, `rdt fe-test`, `rdt fe-coverage` wrap them) |
| `... exec vitest run tests/views/ScansView.test.ts` | One test file |

The app runs as the `fe` compose service (nginx serving the build, `/api/` proxied to `api:8080`):
`docker compose up -d --build fe`, then `http://rauction.docker` (dinghy) or `http://127.0.0.1:${HTTP_PORT:-8080}`.

## Stack

Vue 3, Vuetify (dark theme default, SVG icons from `@mdi/js`), TypeScript, Vite, pnpm, Pinia, vue-router,
vue-query, openapi-fetch, vue-i18n (English only), vitest with happy-dom. Chart.js with vue-chartjs is added
when the first chart is built (knip rejects unused dependencies). Not used: Playwright, d3.

## Layout (`fe/src`, layers import downward only)

- `api/`: `client.ts` (openapi-fetch, base URL empty because the generated paths carry `/api/v1`; a middleware turns every
  non-2xx response into a typed `ApiError`), `errors.ts` (`ApiError`, `errorMessageKey`, retry rule), `queryClient.ts`,
  `unwrap.ts`, `types.ts` (aliases of generated schemas; the only place besides hooks that touches `schema`), `hooks/`
  (one vue-query hook per call: `useMarkets`, `useScans`).
- `stores/`: Pinia for client state only. `market.ts` holds the selected house, persisted in `localStorage`
  (`reconcile` falls back to the first non-empty market).
- `composables/`: `usePagination` (page and size in the URL), `useEnumLabel` (translate API free-text values, unknown shows as is).
- `utils/`: `money.ts` (`formatMoney`), `time.ts`, `number.ts`, `query.ts` (`parseIntParam`), `quality.ts` (`qualityVar`), `safeStorage.ts`.
- `components/common/`: `MoneyText`, `ItemIcon` (36 px, quality border, placeholder), `TimeText`, `ApiErrorAlert` (the one place an
  error becomes text: code to `errors.*` key, with a retry button). `components/layout/`: `AppShell`, `MarketPicker`.
- `views/`: one file per page (`ScansView`; Deals, Items and Item show `PendingView` until built). `router/index.ts`: `/deals`, `/items`,
  `/items/:itemId`, `/scans`, `/` redirects to `/deals`.
- `design-system/`: `theme.ts` is the only place with colours (theme tokens incl. `quality-*` and `money-*`); components use theme
  colours or `rgb(var(--v-theme-...))` (lint rule `local/no-raw-color`). `i18n/en/*.ts`: messages by area.

## Writing a page

Hook in `api/hooks/` (typed result, errors propagate) -> view with `ApiErrorAlert` for `error` -> filters/page via URL helpers -> i18n keys
-> tests in `tests/` mirroring the folder (mock `@/api/client` with `vi.hoisted`, mount with `mountApp` from `tests/helpers/mount.ts`,
fixtures in `tests/helpers/fixtures.ts`). Data table slots are `#item.<column>`.

## Rules

- Strict TypeScript: `no-explicit-any` and `no-non-null-assertion` are errors, `import type` for types.
- Call the API through hooks, not the raw client in a component. Errors propagate to the central handler;
  never swallow them.
- Generated API types and the OpenAPI document are never edited by hand.
- i18n always: no hard-coded user-facing text.
- Money is a copper number everywhere and is displayed only through one formatter:
  `12g 34s 56c`, leading zero units omitted, `0c` for zero, `-` prefix for negatives.
- Sold figures are always labelled "estimated".
- Filters, sort, page, variant and range live in the URL query string so views are bookmarkable;
  changing a filter resets the page, and junk values fall back to defaults.
- Items missing from the catalogue show as `Item #<id>` without icon or category and must not crash.
- Files: soft 300 / hard 500 lines, one job each. Never copy code, abstract it.

## Common mistakes

| Symptom | Fix |
|---|---|
| `pnpm: command not found` or wrong `node_modules` | You ran it on the host; use the container. |
| `Cannot find module '@/api/schema'` | Run `openapi-codegen`; the file is generated and git-ignored. |
| Type errors after an API change | `fe/openapi.json` changed: rerun `openapi-codegen`, then fix the call sites. |
| `any` or `!` rejected | Narrow the type or use a guard. |
| Chart shows copper | Convert to gold (`15000` copper is `1.5`). |
