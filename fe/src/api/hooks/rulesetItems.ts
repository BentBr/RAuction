import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame } from '../keepPrevious'
import type { Page, RulesetItem, RulesetItemDetail, RulesetItemQuery } from '../types'
import { unwrap } from '../unwrap'

/**
 * One page of a ruleset's items with the figures of its three factions. Idle while no ruleset is
 * selected or `params` is `null` (the filters cannot be sent). The key is `[name, ruleset, params]`:
 * the previous page stays while only the params change, never across rulesets.
 */
export function useRulesetItems(
    rulesetKey: MaybeRefOrGetter<string | null>,
    params: MaybeRefOrGetter<RulesetItemQuery | null>,
) {
    return useQuery({
        queryKey: ['rulesetItems', rulesetKey, params],
        enabled: () => toValue(rulesetKey) !== null && toValue(params) !== null,
        placeholderData: keepPreviousWhileSame<Page<RulesetItem>>(() => toValue(rulesetKey)),
        queryFn: async (): Promise<Page<RulesetItem>> => {
            const key = toValue(rulesetKey)
            const query = toValue(params)
            if (key === null || query === null) throw new Error('no ruleset selected')
            const body = await unwrap(client.GET('/api/v1/rulesets/{key}/items', { params: { path: { key }, query } }))
            return { items: body.data, meta: body.meta }
        },
    })
}

/** One item of a ruleset with its three factions and their variants. A 404 means the ruleset does not know it. */
export function useRulesetItem(rulesetKey: MaybeRefOrGetter<string | null>, itemId: MaybeRefOrGetter<number>) {
    return useQuery({
        queryKey: ['rulesetItem', rulesetKey, itemId],
        enabled: () => toValue(rulesetKey) !== null,
        queryFn: async (): Promise<RulesetItemDetail> => {
            const key = toValue(rulesetKey)
            if (key === null) throw new Error('no ruleset selected')
            const body = await unwrap(
                client.GET('/api/v1/rulesets/{key}/items/{item_id}', {
                    params: { path: { key, item_id: toValue(itemId) } },
                }),
            )
            return body.data
        },
    })
}
