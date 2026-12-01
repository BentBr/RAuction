import { useQuery } from '@tanstack/vue-query'

import { client } from '../client'
import type { Market } from '../types'
import { unwrap } from '../unwrap'

const MAX_PAGE_SIZE = 100

/** Every auction house of the installation (empty ones included; the caller decides what to show). */
export function useMarkets() {
    return useQuery({
        queryKey: ['markets'],
        queryFn: async (): Promise<Market[]> => {
            const body = await unwrap(client.GET('/api/v1/markets', { params: { query: { size: MAX_PAGE_SIZE } } }))
            return body.data
        },
        staleTime: 60_000,
    })
}
