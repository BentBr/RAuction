import { keepPreviousData, useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import type { Page, Scan } from '../types'
import { unwrap } from '../unwrap'

/** One page of the scan log of a market; idle while no market is selected. */
export function useScans(
    houseId: MaybeRefOrGetter<number | null>,
    page: MaybeRefOrGetter<number>,
    size: MaybeRefOrGetter<number>,
) {
    return useQuery({
        queryKey: ['scans', houseId, page, size],
        enabled: () => toValue(houseId) !== null,
        placeholderData: keepPreviousData,
        queryFn: async (): Promise<Page<Scan>> => {
            const id = toValue(houseId)
            if (id === null) throw new Error('no market selected')
            const body = await unwrap(
                client.GET('/api/v1/markets/{house_id}/scans', {
                    params: { path: { house_id: id }, query: { page: toValue(page), size: toValue(size) } },
                }),
            )
            return { items: body.data, meta: body.meta }
        },
    })
}
