import { useQuery } from '@tanstack/vue-query'

import { client } from '../client'
import type { Category } from '../types'
import { unwrap } from '../unwrap'

const MAX_PAGE_SIZE = 100
const ONE_HOUR_MS = 3_600_000

/** The item classes with their subclasses; they change with the catalogue, so they are kept for an hour. */
export function useCategories() {
    return useQuery({
        queryKey: ['categories'],
        staleTime: ONE_HOUR_MS,
        queryFn: async (): Promise<Category[]> => {
            const body = await unwrap(client.GET('/api/v1/categories', { params: { query: { size: MAX_PAGE_SIZE } } }))
            return body.data
        },
    })
}
