import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import type { ItemTooltip } from '../types'
import { unwrap } from '../unwrap'

/**
 * The answer stays valid for an hour and is kept for as long, also while no card shows it; one request
 * serves every hover and every page showing the item.
 */
const STALE_MS = 3_600_000

/**
 * The in-game style tooltip of an item with its catalogue header. The route does not depend on
 * the ruleset. Idle while `enabled` is false, so a card that is not about to open asks nothing.
 */
export function useItemTooltip(itemId: MaybeRefOrGetter<number>, enabled: MaybeRefOrGetter<boolean> = true) {
    return useQuery(() => {
        const id = toValue(itemId)
        return {
            queryKey: ['item-tooltip', id],
            enabled: toValue(enabled),
            staleTime: STALE_MS,
            gcTime: STALE_MS,
            queryFn: async (): Promise<ItemTooltip> => {
                const body = await unwrap(
                    client.GET('/api/v1/items/{item_id}/tooltip', { params: { path: { item_id: id } } }),
                )
                return body.data
            },
        }
    })
}
