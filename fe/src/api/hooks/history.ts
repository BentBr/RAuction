import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { History, HistoryRange } from '../types'
import { unwrap } from '../unwrap'

/**
 * The price history of an item variant in a market, oldest point first, with the range its points
 * belong to; idle without a market. A change of range keeps the previous range's points (and
 * their range) on screen until the new ones arrive; another market, item or variant does not.
 */
export function useHistory(
    houseId: MaybeRefOrGetter<number | null>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    range: MaybeRefOrGetter<HistoryRange>,
) {
    return useQuery(() => {
        const house = toValue(houseId)
        const item = toValue(itemId)
        const variantKey = toValue(variant)
        const rangeName = toValue(range)
        const selection = selectionKey(house, item, variantKey)
        return {
            queryKey: ['history', selection, rangeName],
            enabled: house !== null,
            placeholderData: keepPreviousWhileSame<History>(selection),
            queryFn: async (): Promise<History> => {
                if (house === null) throw new Error('no market selected')
                const body = await unwrap(
                    client.GET('/api/v1/markets/{house_id}/items/{item_id}/history', {
                        params: {
                            path: { house_id: house, item_id: item },
                            query: { variant: variantKey, range: rangeName },
                        },
                    }),
                )
                return { range: rangeName, points: body.data }
            },
        }
    })
}
