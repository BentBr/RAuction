import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { isRetryable } from '../errors'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { DealPage, DealThresholds, RulesetDeal, RulesetDealQuery } from '../types'
import { unwrap } from '../unwrap'

const STALE_MS = 60_000
const DEFAULTS_STALE_MS = 3_600_000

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
            placeholderData: keepPreviousWhileSame<DealPage>(selection),
            queryFn: async (): Promise<DealPage> => {
                if (key === null || query === null) throw new Error('no ruleset selected')
                const body = await unwrap(
                    client.GET('/api/v1/rulesets/{key}/deals', { params: { path: { key }, query } }),
                )
                return { items: body.data, meta: body.meta, settings: body.settings }
            },
        }
    })
}

/**
 * The server's default thresholds of the suggested buys, read from a one-row page of a ruleset's
 * deals without any setting, so they are known whatever the filtered request does (it is not sent
 * for an invalid setting, and an error carries no settings). Idle while no ruleset is selected.
 */
export function useDealDefaults(rulesetKey: MaybeRefOrGetter<string | null>) {
    return useQuery(() => {
        const key = toValue(rulesetKey)
        return {
            queryKey: ['dealDefaults', key],
            enabled: key !== null,
            staleTime: DEFAULTS_STALE_MS,
            // A held lone days value waits for these: give up after one retry.
            retry: (count: number, error: unknown) => count < 1 && isRetryable(error),
            queryFn: async (): Promise<DealThresholds> => {
                if (key === null) throw new Error('no ruleset selected')
                const body = await unwrap(
                    client.GET('/api/v1/rulesets/{key}/deals', { params: { path: { key }, query: { size: 1 } } }),
                )
                return body.settings.defaults
            },
        }
    })
}

/**
 * The suggested buys of one item in a ruleset's three houses (every variant), scored with the given
 * settings; none given means the server defaults. Idle while no ruleset is selected.
 */
export function useItemDeals(
    rulesetKey: MaybeRefOrGetter<string | null>,
    itemId: MaybeRefOrGetter<number>,
    settings: MaybeRefOrGetter<Record<string, number>>,
) {
    return useQuery(() => {
        const key = toValue(rulesetKey)
        const item = toValue(itemId)
        const query = { ...toValue(settings), item_id: item, size: 100 }
        return {
            queryKey: ['rulesetDeals', 'item', key, query],
            enabled: key !== null,
            staleTime: STALE_MS,
            queryFn: async (): Promise<RulesetDeal[]> => {
                if (key === null) throw new Error('no ruleset selected')
                const body = await unwrap(
                    client.GET('/api/v1/rulesets/{key}/deals', { params: { path: { key }, query } }),
                )
                return body.data
            },
        }
    })
}
