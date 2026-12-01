import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { Page, RulesetDeal, RulesetDealQuery } from '../types'
import { unwrap } from '../unwrap'

const STALE_MS = 60_000

/**
 * One page of a ruleset's suggested buys, best first. Idle while no ruleset is selected or `params`
 * is `null` (a setting cannot be sent). The key is `[name, selection, paging]`: the previous page
 * stays while only the page or its size change, never across rulesets, factions or settings.
 */
export function useRulesetDeals(
    rulesetKey: MaybeRefOrGetter<string | null>,
    params: MaybeRefOrGetter<RulesetDealQuery | null>,
) {
    return useQuery(() => {
        const key = toValue(rulesetKey)
        const query = toValue(params)
        const { page, size, ...settings } = query ?? {}
        const selection = selectionKey(key, settings)
        return {
            queryKey: ['rulesetDeals', selection, { page, size }],
            enabled: key !== null && query !== null,
            staleTime: STALE_MS,
            placeholderData: keepPreviousWhileSame<Page<RulesetDeal>>(selection),
            queryFn: async (): Promise<Page<RulesetDeal>> => {
                if (key === null || query === null) throw new Error('no ruleset selected')
                const body = await unwrap(
                    client.GET('/api/v1/rulesets/{key}/deals', { params: { path: { key }, query } }),
                )
                return { items: body.data, meta: body.meta }
            },
        }
    })
}
