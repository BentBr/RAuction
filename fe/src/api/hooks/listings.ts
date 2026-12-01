import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { Listing, Page } from '../types'
import { unwrap } from '../unwrap'

/**
 * One page of the active listings of an item variant in a market, cheapest first; idle without a
 * market. The key is `[name, selection, paging]`: the previous page stays only while the page or
 * its size change, not across markets, items or variants.
 */
export function useListings(
    houseId: MaybeRefOrGetter<number | null>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    page: MaybeRefOrGetter<number>,
    size: MaybeRefOrGetter<number>,
) {
    return useQuery(() => {
        const house = toValue(houseId)
        const item = toValue(itemId)
        const variantKey = toValue(variant)
        const selection = selectionKey(house, item, variantKey)
        const paging = { page: toValue(page), size: toValue(size) }
        return {
            queryKey: ['listings', selection, paging],
            enabled: house !== null,
            placeholderData: keepPreviousWhileSame<Page<Listing>>(selection),
            queryFn: async (): Promise<Page<Listing>> => {
                if (house === null) throw new Error('no market selected')
                const body = await unwrap(
                    client.GET('/api/v1/markets/{house_id}/items/{item_id}/listings', {
                        params: { path: { house_id: house, item_id: item }, query: { variant: variantKey, ...paging } },
                    }),
                )
                return { items: body.data, meta: body.meta }
            },
        }
    })
}
