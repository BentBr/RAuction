import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { Page, Scan } from '../types'
import { unwrap } from '../unwrap'

/** One page of the scan log of a market; idle while no market is selected. The key is `[name, market, paging]`. */
export function useScans(
    houseId: MaybeRefOrGetter<number | null>,
    page: MaybeRefOrGetter<number>,
    size: MaybeRefOrGetter<number>,
) {
    return useQuery(() => {
        const id = toValue(houseId)
        const selection = selectionKey(id)
        const paging = { page: toValue(page), size: toValue(size) }
        return {
            queryKey: ['scans', selection, paging],
            enabled: id !== null,
            placeholderData: keepPreviousWhileSame<Page<Scan>>(selection),
            queryFn: async (): Promise<Page<Scan>> => {
                if (id === null) throw new Error('no market selected')
                const body = await unwrap(
                    client.GET('/api/v1/markets/{house_id}/scans', {
                        params: { path: { house_id: id }, query: paging },
                    }),
                )
                return { items: body.data, meta: body.meta }
            },
        }
    })
}
