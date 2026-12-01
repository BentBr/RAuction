import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import type { HistoryPoint, HistoryRange } from '../types'
import { unwrap } from '../unwrap'

/** The price history of an item variant in a market, oldest point first; idle without a market. */
export function useHistory(
    houseId: MaybeRefOrGetter<number | null>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    range: MaybeRefOrGetter<HistoryRange>,
) {
    return useQuery({
        queryKey: ['history', houseId, itemId, variant, range],
        enabled: () => toValue(houseId) !== null,
        queryFn: async (): Promise<HistoryPoint[]> => {
            const house = toValue(houseId)
            if (house === null) throw new Error('no market selected')
            const body = await unwrap(
                client.GET('/api/v1/markets/{house_id}/items/{item_id}/history', {
                    params: {
                        path: { house_id: house, item_id: toValue(itemId) },
                        query: { variant: toValue(variant), range: toValue(range) },
                    },
                }),
            )
            return body.data
        },
    })
}
