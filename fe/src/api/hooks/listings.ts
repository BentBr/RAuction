import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame } from '../keepPrevious'
import type { Listing, Page } from '../types'
import { unwrap } from '../unwrap'

/**
 * One page of the active listings of an item variant in a market, cheapest first; idle without a
 * market. The key is `[name, market, item, variant, page, size]`.
 */
export function useListings(
    houseId: MaybeRefOrGetter<number | null>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    page: MaybeRefOrGetter<number>,
    size: MaybeRefOrGetter<number>,
) {
    return useQuery({
        queryKey: ['listings', houseId, itemId, variant, page, size],
        enabled: () => toValue(houseId) !== null,
        placeholderData: keepPreviousWhileSame<Page<Listing>>(() => toValue(houseId)),
        queryFn: async (): Promise<Page<Listing>> => {
            const house = toValue(houseId)
            if (house === null) throw new Error('no market selected')
            const body = await unwrap(
                client.GET('/api/v1/markets/{house_id}/items/{item_id}/listings', {
                    params: {
                        path: { house_id: house, item_id: toValue(itemId) },
                        query: { variant: toValue(variant), page: toValue(page), size: toValue(size) },
                    },
                }),
            )
            return { items: body.data, meta: body.meta }
        },
    })
}
