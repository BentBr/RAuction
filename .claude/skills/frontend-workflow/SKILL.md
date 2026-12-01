---
name: frontend-workflow
description: Use when working on the RAuction frontend (Vue 3 / Vuetify, strict TypeScript) - the container-only tooling rule (never run pnpm or node on the host), and the conventions for money display, estimated sold figures, i18n and URL-driven filters.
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
vue-query, openapi-fetch, vue-i18n (English only), vitest with happy-dom. Chart.js with vue-chartjs for the price charts
(`plugins/charts.ts` registers only the parts in use). Not used: Playwright, d3.

## Layout (`fe/src`, layers import downward only)

- `api/`: `client.ts` (openapi-fetch, base URL empty because the generated paths carry `/api/v1`; a middleware turns every
  non-2xx response into a typed `ApiError`), `errors.ts` (`ApiError`, `errorMessageKey`, retry rule), `queryClient.ts`,
  `unwrap.ts`, `keepPrevious.ts` (`selectionKey` and `keepPreviousWhileSame`, see "Writing a page"), `types.ts` (aliases of generated schemas; the only place besides hooks that touches `schema`), `hooks/`
  (one vue-query hook per call: `useRulesets`, `useScans`, `useHealth`), `rulesetListings.ts` (which rulesets have listings, their total).
- `stores/`: Pinia for client state only. `ruleset.ts` holds the selected game ruleset key, persisted in `localStorage`
  (`rauction.ruleset`; `reconcile` runs only on a loaded list: it keeps the key while the ruleset is listed with listings, else takes the first one that has some, so a loading or failed list never clears the stored choice) and `replacedBy`, the key of the ruleset shown in the notice when a link named an unavailable one (`setRuleset` to another ruleset clears it). `theme.ts` holds `light` or `dark` (`rauction.theme`, first visit follows `prefers-color-scheme`); `useApplyTheme` puts it on Vuetify, the page background and the browser theme colour. `public/theme-init.js` (a synchronous same-origin script in the head, so the content security policy stays strict) paints the stored theme's `background` token before the first frame; a test keeps its colours equal to the tokens. `pageTitle.ts` holds a page's own document title.
- `composables/`: `usePagination` (page and size in the URL), `useEnumLabel` (translate API free-text values, unknown shows as is), `useDocumentTitle`, `useFactionLabel` (faction name and cities), `useActiveRuleset` (the chosen ruleset only while the address names it too; every ruleset page and hook reads this, so nothing is requested while the two differ), `useRulesetUrl` (the app shell's sync, once the ruleset list has loaded: a selectable `?ruleset=` wins and is stored, else the stored or first selectable ruleset is written with `replace`, and an unknown key sets the notice; the notice ends on another page, on an address naming another ruleset and on any ruleset choice), `useSelectedRuleset` (the active ruleset from the loaded list), `useRulesetQueryReset` (keeps the address in step with the store: when the chosen ruleset changes by a path other than the picker while the address names another one, the address takes the new ruleset and drops the `RULESET_SCOPED_QUERY` keys, `page`, `faction`, `factions` and `variant`; a list view with another ruleset-scoped filter adds its key there), `useRulesetChoice` (what the picker calls: writes the new `ruleset` and clears those keys in the address first, then changes the store, so no request pairs the new ruleset with the old page, and removes the unavailable-ruleset notice) and `useRulesetTo` (builds the `to` of every link to a ruleset page with the chosen ruleset in its query, so a link opened in a new tab or copied keeps it; navigation links, item links and the back link use it), `useFactionFilter` (`?faction=` of a ruleset's houses; default first non-empty or the view's `preferred` faction, junk or a missing house falls back; an explicit choice is always written, also when it is the default), `useItemFilters` (the item list filters in the URL, any change resets `page`; `?factions=` is a normalised subset of the three houses, absent when all are selected, and a sort on the price of an unselected house falls back to the default sort), `useDealFilters` (`?faction=`, all houses when absent, and the optional thresholds `min_discount`, `min_sold`, `max_share`, `window_days`, `min_days` kept as typed so a bad value shows a field error and sends no request; given the server defaults it also checks the minimum of days against the default look-back and the reverse), `useItemVariant` (`?variant=`; the default is the plain item when any faction lists it, else the cheapest listed variant; every choice is written to the URL), `useChoiceParam` (one choice kept in the URL, absent when it is the default; the base of `useHistoryRange` and `useHistoryMetric`), `useHistoryRange` (`?range=`, default week), `useHistoryMetric` (`?metric=`, lowest price by default), `useNow` and `useUtcToday` (the clock read every minute, and the start of the UTC day, which changes once a day so charts depend on that and are not rebuilt every minute), `useEchoGuard` (tells a field's own reported value coming back from an outside change, for debounced inputs), `useQueryPatch` (the one writer of the URL query: it replaces the query from the query as it will be, shared per router, so two components committing in the same moment both land; `usePagination`, `useFactionFilter`, `useItemVariant`, `useHistoryRange`, the filters and the ruleset reset all write through it), `useDebouncedCall` and `useDebouncedText` (commit 300 ms after the last keystroke, at once on `flush` (blur, Enter) and when the field goes away; a value equal to the current one is not committed; an outside change drops a pending commit; a cleared field reads as empty), `useMoneyText` (copper as text for chart axes), `useChartColors` (faction, text and grid colours of the active theme, so charts follow a theme change), `usePageTitle` (a page names its own document title, e.g. the item name), `useVariantText` (`variantText` bound to the active language; every place that shows a variant uses it; the raw key stays the value in URLs and requests). The item page's variant select sorts the plain item first, then by name and level, and gets a search field above ten variants; the middle dot between joined texts is `common.separator`.
- `utils/`: `money.ts` (`PRICE_COLUMN_CH`, the one fixed width of the price part of every lowest-price cell, so prices share a right edge; `formatMoney`, `toCopper`, `moneyParts` and `moneyText` with the unit letters passed in), `time.ts` and `locale.ts` (every date and time is formatted in the browser's locale through `dateFormat` and `relativeFormat`), `number.ts` (`formatCount`, `isItemId`), `digits.ts` (`sanitizeDigits`), `query.ts` (`parseOptionalInt` with `min`, `max`, `maxDigits` and `allowed`, `parseIntParam` as its fallback form, `parseBoolParam`, `parseChoiceParam`), `quality.ts` (`qualityVar`), `faction.ts` (`FACTIONS`, `parseFaction`, `parseFactionList` for a comma-separated subset in house order, all three when none is valid, and `factionListParam`, its query value or `null` for all three), `tableLayout.ts` (`ITEM_COLUMN_MIN_WIDTH` of the Item column), `duration.ts` (`formatMicrosAsMs`, `formatAge`), `safeStorage.ts`, `itemFilters.ts` (parse, serialise and validate the item list filters), `itemFigures.ts` (cheapest faction, totals), `history.ts` (`buildHistorySeries` merges the three factions' histories on their timestamps, gaps as `null`; `historyFormats` writes daily points in UTC), `variants.ts` (`mergeVariants`, `defaultVariant`, `resolveVariant`, `variantPrices`, `variantText`: "Standard", "of the Monkey (Agility, Stamina) · level 16", "Level 16" or the raw key, from the key and the API's `variant_label`; `variantLabels`, `sortVariantOptions`), `variantStats.ts` (the stats that have an i18n label; another one shows capitalised), `dealSettings.ts` (parse and validate the thresholds, percent to basis points, discount in tenths of a percent with integer arithmetic; `defaultText` shows a server default as the form does, `effectiveDealSettings` the values in effect for the collapsed panel's summary, `needsDealDefaults` whether a lone days value must wait for the defaults). `api/rulesetItemQuery.ts` turns the filters into the API query (`null` when a minimum is above its maximum, so no request is sent); `api/dealQuery.ts` does the same for the deals (`null` while a threshold is invalid; the days fields are also checked against the server defaults), `useDealDefaults` in `api/hooks/rulesetDeals.ts` reads those defaults with a one-row deals request without settings (long stale time, keyed by ruleset), so placeholders, the summary and the days check work when the filtered request is not sent or fails, and a lone days value from a link is held until they are known, `api/dealRejection.ts` maps a 400 to the setting it names (range text at that field) or to the server text for another named parameter, and the list hooks build their options per selection (see "Writing a page").
- `components/common/`: `CopperInput` (one outlined box with a floating label and gold, silver and copper fields, each with a g, s or c suffix in the money colour; bound as copper, debounced, a non-integer is an error; a `role="group"` named like the field, the label points at the first field, a message is tied to every field with `aria-describedby` and `aria-invalid`), `FilterGroup` (two related fields under one name), `DigitsField` (a digits-only text field, debounced, rejected characters leave the visible input too), `RulesetGate` (wraps the four ruleset pages: until a ruleset is selected it shows loading, the load error with a retry, "no ruleset has data yet" or the select hint; above them the closable notice that a linked ruleset is not available, naming the ruleset shown instead), `FactionToggle` (a labelled `role="group"`; choose one of the three houses; `all-label` adds an "all houses" button; a missing house is `aria-disabled`, focusable, with a tooltip and a visible note), `FactionMultiToggle` (a labelled `role="group"` of three toggle buttons in the faction colours, any subset but never none, `aria-pressed`; the last selected house is `aria-disabled`), `MoneyText` (dash for a non-finite number), `ItemIcon` (36 px, quality border, placeholder), `TimeText`,
  `ItemTooltip` (the in-game style card of an item from `useItemTooltip`: quality-coloured name with the variant suffix, item level, then the game's line order; equip bonuses carry a hidden "bonus" marker; a Classic-sourced tooltip has a footer; without stored details it shows the catalogue header and a note), `ItemTooltipPanel` (the card with its own request: name and progress bar while loading, a short muted message on failure, never the page error alert), `ItemTooltipTrigger` (wraps an item link; opens the card 250 ms after hover and at once on keyboard focus, closes on leave, blur and Escape, stays open under the pointer, never on touch; the slot gets `describedby` for `aria-describedby`; the tooltip is requested only when it opens, kept for an hour; `useHoverCard` holds the timing), `FactionChip` (faction name in its colour, cities as tooltip and `aria-label`), `QueryState` (loading, error with retry, empty and content in one wrapper; with `hasData` a failed refetch keeps the data and shows a compact warning with retry), `ApiErrorAlert` (used by `QueryState`: code to `errors.*` key; no retry for a 400 or 404, which a retry cannot fix). `components/layout/`: `AppShell`, `RulesetPicker` (one option per ruleset with listings), `ThemeSwitch`.
- `components/items/` (filters in two rows, table, price cell, `LowestPrice`: the price right-aligned in its own part and the faction badges in the next, one line in the card form) and `components/item/` (faction cards that follow the chosen variant, `ItemDetails` (the tooltip inline beside or under the header, for the chosen variant), variant select, price history charts where the bar of the current UTC day is lighter and reads "today so far", listings) belong to `ItemsView` and `ItemView`; `components/deals/` (filters, the settings panel, open by default with its collapsed state kept in `rauction.dealSettingsCollapsed` through `safeStorage` and, collapsed, a one-line summary of the values in effect with the user's own values emphasised, table with page totals) to `DealsView`. `views/`: one file per page (`ScansView` and `ItemView` with a faction toggle, `ItemsView` with server-side filters and sort, `HealthView`; `DealsView` with the faction and threshold filters). `router/previousPage.ts` remembers the address left on a move to another path, so the back link of an item page returns to the list with its filters. `router/index.ts`: `/deals`, `/items`,
  `/items/:itemId`, `/scans`, `/health`, `/` redirects to `/deals`. The four data pages carry `meta.rulesetScoped` and `?ruleset=<key>` in their address; `router/rulesetGuard.ts` adds a ruleset to in-app navigation that lacks one (the ruleset of the page being left wins over the stored one, so a deep link whose list has not loaded keeps its own; `useRulesetTo` follows the same rule for rendered links) (not on the first navigation of a visit, which `useRulesetUrl` validates), `/health` has none.
- `design-system/`: `theme.ts` is the only place with colours (dark and light theme tokens incl. `quality-*`, `money-*` and `faction-*`); components use theme
  colours or `rgb(var(--v-theme-...))` (lint rule `local/no-raw-color`). `i18n/en/*.ts`: messages by area.

## Writing a page

Every new page touches these places, in this order:

1. **Hook** in `api/hooks/` (typed result, errors propagate). A list hook calls `useQuery(() => ({ ... }))` with a key `[name, selection, paging]`, where
   `selection = selectionKey(...)` of everything but page and size (ruleset or market, filters, sort, variant), and
   `placeholderData: keepPreviousWhileSame(selection)`: the old rows stay only while the page or its size change. Build the options in the
   function (not once): TanStack reuses a placeholder whose function did not change, which would show old rows across a selection change made during a request.
2. **View** in `views/` that wraps its data in `QueryState` (`error`, `pending`, `fetching`, `empty`, `empty-text`, `@retry="refetch()"`).
   It is the one way to show loading, error with retry and empty states; the empty text never shows next to an error.
3. **Route** in `router/index.ts` with `meta.titleKey` (an `nav.*` i18n key: it sets the document title).
4. **Navigation entry** in the `links` of `components/layout/AppShell.vue` (a `<nav>` of real links).
5. **i18n** messages in a new area file `i18n/en/<area>.ts`, registered in `i18n/en/index.ts`. Areas are merged shallowly, so
   top-level keys must be unique across areas (`tests/i18n.test.ts` fails on a duplicate).
6. **URL state**: page and size through `usePagination`; other filters through the helpers in `utils/query.ts`. A typed field commits through `useDebouncedText` or `DigitsField`, never per keystroke. A value in the URL is valid or dropped, never cut into another value. A page past the end shows `common.noRowsOnPage`, not the empty-list text.
7. **Tests** in `tests/` mirroring the folder: mock `@/api/client` with `vi.hoisted`, mount with `mountApp`
   (`tests/helpers/mount.ts`), fixtures in `tests/helpers/fixtures.ts`; await URL changes with `vi.waitFor`. Cover the loading,
   error (with retry) and empty states and that a changed selection does not show the old rows. Data table slots are `#item.<column>`.

Enum-to-text maps fed by a contract enum (`scans.errorKinds`, `errors`, `faction`, `item.history.ranges`) are typed `satisfies Record<ContractEnum, string>`, so `typecheck` fails when the contract and the texts drift.

Layout: data tables use the `card-table` class with `mobile-breakpoint="md"` (rows become cards on narrow screens), the page itself never scrolls sideways (no `overflow-x: hidden` on `html`); check at
390 px. Text that explains a status must be reachable without hover (visible, or `.visually-hidden`).

## Rules

- Strict TypeScript: `no-explicit-any` and `no-non-null-assertion` are errors, `import type` for types.
- Call the API through hooks, not the raw client in a component. Errors propagate to the view, which shows them with
  `QueryState` (`ApiErrorAlert` maps the error code to text); never swallow them.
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
| Chart axis shows copper | Format prices with `useMoneyText` (gold, silver, copper text), never as a bare number. |
| Chart colours stay after a theme change | Read them from `useChartColors`, not from constants. |
