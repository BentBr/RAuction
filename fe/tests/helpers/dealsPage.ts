import { flushPromises } from '@vue/test-utils'
import type { Mock } from 'vitest'

import type { DealThresholds, RulesetDeal } from '@/api/types'
import DealsView from '@/views/DealsView.vue'

import { DEAL_DEFAULTS, DEAL_SETTINGS } from './fixtures'
import { CATEGORIES } from './itemsList'
import { mountApp, withRuleset } from './mount'

export const DEALS = '/api/v1/rulesets/{key}/deals'

/** The body of a deals response: the rows, the paging and the settings block. */
export function dealsBody(deals: RulesetDeal[], total = deals.length, defaults: DealThresholds = DEAL_DEFAULTS) {
    return {
        data: deals,
        meta: { page: 1, size: 50, total },
        settings: defaults === DEAL_DEFAULTS ? DEAL_SETTINGS : { applied: defaults, defaults },
    }
}

/** Answer the categories with `CATEGORIES` and every other call of the mocked client with the given deals. */
export function respondDeals(get: Mock, deals: RulesetDeal[], total = deals.length): void {
    get.mockImplementation((path: string) =>
        path === '/api/v1/categories'
            ? Promise.resolve({ data: { data: CATEGORIES, meta: { page: 1, size: 100, total: CATEGORIES.length } } })
            : Promise.resolve({ data: dealsBody(deals, total) }),
    )
}

type DealCall = { params: { path: { key: string }; query: Record<string, unknown> } }

function allDealCalls(get: Mock): DealCall[] {
    return get.mock.calls.filter(([path]) => path === DEALS).map(([, options]) => options)
}

/** The deals requests of the page's filters and paging (not the one-row request for the defaults). */
export function dealCalls(get: Mock): DealCall[] {
    return allDealCalls(get).filter((call) => call.params.query['size'] !== 1)
}

/** The one-row requests that read the server defaults. */
export function defaultsCalls(get: Mock): DealCall[] {
    return allDealCalls(get).filter((call) => call.params.query['size'] === 1)
}

/** The query of the latest deals request. */
export function lastDealQuery(get: Mock): Record<string, unknown> {
    return dealCalls(get).at(-1)?.params.query ?? {}
}

/** Mount the deals page of a ruleset (stored as the chosen one) and let its requests settle. */
export async function mountDealsPage(route = '/deals', rulesetKey: string | null = 'pvp') {
    if (rulesetKey !== null) localStorage.setItem('rauction.ruleset', rulesetKey)
    const result = await mountApp(DealsView, { route: rulesetKey === null ? route : withRuleset(route, rulesetKey) })
    await flushPromises()
    return result
}
