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

There is no host Node or pnpm (org policy). Every frontend command (install, test, lint, typecheck,
build) runs in a container defined in the compose files; never `pnpm`, `node`, `npx` or `vite` on the
host.

## Stack

Vue 3, Vuetify (dark theme default), TypeScript, Vite, pnpm, Pinia, vue-router, vue-query,
openapi-fetch, vue-i18n (English only), Chart.js with vue-chartjs, vitest. Not used: Playwright, d3.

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
| `any` or `!` rejected | Narrow the type or use a guard. |
| Chart shows copper | Convert to gold (`15000` copper is `1.5`). |
