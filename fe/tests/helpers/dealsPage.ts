import { flushPromises } from '@vue/test-utils'
import type { Mock } from 'vitest'

import type { DealThresholds, RulesetDeal } from '@/api/types'
import DealsView from '@/views/DealsView.vue'

import { DEAL_DEFAULTS, DEAL_SETTINGS } from './fixtures'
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

/** Answer every call of the mocked client with the given deals. */
export function respondDeals(get: Mock, deals: RulesetDeal[], total = deals.length): void {
    get.mockResolvedValue({ data: dealsBody(deals, total) })
}

/** The options of every deals request the mocked client got. */
export function dealCalls(get: Mock): { params: { path: { key: string }; query: Record<string, unknown> } }[] {
    return get.mock.calls.filter(([path]) => path === DEALS).map(([, options]) => options)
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
