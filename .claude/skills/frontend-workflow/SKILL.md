---
name: frontend-workflow
description: Use when working in fe/ (planned) - building or debugging Vue 3 / Vuetify components, views, Pinia stores, the openapi-fetch client and vue-query hooks, i18n, Chart.js charts, URL-driven filters, money formatting, or Vitest tests; or when lint, typecheck or codegen misbehave. Covers the container-only tooling rule (never run pnpm or node on the host) and the strict-TS regime. Load before editing anything under fe/.
paths:
  - "fe/**"
---

# Frontend workflow (Vue 3 + Vuetify + strict TS, planned)

`fe/` does not exist yet; plan Tasks 12 to 15 build it, modelled on `my-family`'s `fe/`. Domain terms:
`project-concepts`. Method: superpowers:systematic-debugging, superpowers:test-driven-development.

## Container-only tooling (non-negotiable)

There is no host Node or pnpm (org policy). Every command runs in a container through
`scripts/fe-in-container.sh <pnpm-script>` (planned, built with the frontend); never `pnpm`, `node`,
`npx` or `vite` on the host. Scripts: `install`, `test`, `lint`, `format:check`, `typecheck`, `knip`,
`build`. The compose `fe` service is nginx serving `dist/` and proxying `/api/` to `api:8080`,
published on `127.0.0.1:${HTTP_PORT}`; the `node` service is the tooling container.

## Stack and layers (`fe/src`, planned)

Vue 3, Vuetify 4 (dark theme default), TypeScript, Vite, pnpm, Pinia, vue-router, vue-query,
openapi-fetch, vue-i18n (English only for now), Chart.js with vue-chartjs, vitest. Not used: Playwright,
vite-ssg, d3, `@unhead/vue`.

```
api/          client.ts (openapi-fetch, base /api/v1), queryClient.ts, schema.d.ts (generated), hooks/
components/   layout/ (AppShell, MarketPicker), common/ (MoneyText, ItemIcon), items/, item/, deals/
views/        ScansView, ItemsView, ItemView, DealsView
stores/       market.ts (houseId, setHouse; localStorage; defaults to first non-empty market)
composables/  useItemQuery (filters, sort, page in the URL query string)
utils/        money.ts, time.ts, chartData.ts
plugins/      vuetify.ts        i18n/   index.ts, en/
router/       /deals /items /items/:itemId /scans; / redirects to /deals
```

Small files, one job each. Layers import downward only: `components` may not import `views`;
`stores`, `api`, `composables` may not import `views` or `components`; `utils` imports none of them
(eslint-enforced, as in `my-family`).

## Rules

- Call the API through hooks in `src/api/hooks/` (`useItems`, `useCategories`, `useItem`,
  `useListings`, `useHistory`, `useDeals`), never the raw client in a component. Errors propagate to the
  central query client handler; never swallow them.
- `schema.d.ts` and `fe/openapi.json` are generated: after any backend route change run `rdt openapi`;
  `rdt openapi-check` fails on drift. Never hand-edit them. Do not import `@/api/schema*` outside
  `src/api/`.
- i18n always: no hard-coded template text (lint rule); add keys under `src/i18n/en/`.
- Money is a copper number everywhere; display only through `formatMoney` / `<MoneyText :copper>`:
  `12g 34s 56c`, leading zero units omitted, `0c` for zero, `-` prefix for negatives. Chart axes show
  gold with two decimals.
- Filters, sort, page, variant and range live in the URL query string so views are bookmarkable
  (`?search=&class=&subclass=&quality=&level_min=&level_max=&price_min=&price_max=&listed=1&sort=&desc=&page=`).
  Changing a filter resets `page` to 1; junk values (`page=abc`) fall back to defaults. Price filters are
  typed in gold and sent in copper. Search input is debounced 300 ms.
- Items list: server-side paging and sorting (`v-data-table-server`, 50 rows). Items missing from the
  catalogue show as `Item #<id>` without icon or category and must not crash. "Listed now only" is on by
  default.
- Item view: default range `week`, default variant the one with most listed quantity, picker hidden with
  one variant, "no history yet" text instead of an empty chart, listings paged 25 rows. Sold bars are
  labelled "estimated" in legend and tooltip.
- Deals view: sliders for discount (5 to 90 %, step 5, sent as `min_discount_bps`) and minimum sold per day
  (1 to 500), debounced, kept in the URL. A fixed note says sold figures are estimates and that fewer than
  `min_days` days of data hide an item. Rows link to the item view.
- `ItemIcon`: 36 px, quality-coloured border, placeholder when the URL is null or empty; icons load
  directly from Blizzard's render host.

## Strict-TS regime

`strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `verbatimModuleSyntax`.
`no-explicit-any` and `no-non-null-assertion` are errors; `import type` for types; `knip` fails on dead
exports and dependencies. Prettier matches `.editorconfig`. Files: soft 300 / hard 500 lines.

## Tests (vitest, `fe/tests/*.test.ts`)

Cover: `formatMoney` and `MoneyText` cases, market store selection, `useItemQuery` parsing, the chart data
helpers, `CategoryTree` events, and the views with a mocked client (rows, empty state, error alert).
Run `./scripts/fe-in-container.sh test`. Verify UI changes in a real browser against the running stack,
confirming the console has no errors.

## Common mistakes

| Symptom | Fix |
|---|---|
| `pnpm: command not found` or wrong `node_modules` | You ran it on the host; use the container script. |
| Types stale after a backend change | `rdt openapi`. |
| `any` or `!` rejected | Narrow the type or use a guard. |
| Lint error on template text | Use `t('...')` and add the key. |
| Chart shows copper | Convert to gold in `chartData.ts` (`15000` copper is `1.5`). |
