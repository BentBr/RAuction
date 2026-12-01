import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { Page, RulesetItem, RulesetItemDetail, RulesetItemQuery } from '../types'
import { isItemId } from '@/utils/number'

import { unwrap } from '../unwrap'

/**
 * One page of a ruleset's items with the figures of its three factions. Idle while no ruleset is
 * selected or `params` is `null` (the filters cannot be sent). The key is `[name, selection,
 * paging]`: the previous page stays only while the page or its size change, not when the ruleset,
 * a filter or the sort order does.
 */
export function useRulesetItems(
    rulesetKey: MaybeRefOrGetter<string | null>,
    params: MaybeRefOrGetter<RulesetItemQuery | null>,
) {
    return useQuery(() => {
        const key = toValue(rulesetKey)
        const query = toValue(params)
        const { page, size, ...filters } = query ?? {}
        const selection = selectionKey(key, filters)
        return {
            queryKey: ['rulesetItems', selection, { page, size }],
            enabled: key !== null && query !== null,
            placeholderData: keepPreviousWhileSame<Page<RulesetItem>>(selection),
            queryFn: async (): Promise<Page<RulesetItem>> => {
                if (key === null || query === null) throw new Error('no ruleset selected')
                const body = await unwrap(
                    client.GET('/api/v1/rulesets/{key}/items', { params: { path: { key }, query } }),
                )
                return { items: body.data, meta: body.meta }
            },
        }
    })
}

/** One item of a ruleset with its three factions and their variants. A 404 means the ruleset does not know it. */
export function useRulesetItem(rulesetKey: MaybeRefOrGetter<string | null>, itemId: MaybeRefOrGetter<number>) {
    return useQuery({
        queryKey: ['rulesetItem', rulesetKey, itemId],
        enabled: () => toValue(rulesetKey) !== null && isItemId(toValue(itemId)),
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
