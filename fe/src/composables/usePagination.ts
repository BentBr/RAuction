import { computed } from 'vue'
import { type LocationQuery, useRoute } from 'vue-router'

import { parseIntParam } from '@/utils/query'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

export const PAGE_SIZES = [10, 25, 50, 100] as const
const DEFAULT_SIZE = 50

/** Page and page size of a list view, kept in the URL (`?page=2&size=25`). Junk falls back to the defaults. */
export function usePagination() {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const sizeOf = (query: LocationQuery): number => parseIntParam(query['size'], DEFAULT_SIZE, { allowed: PAGE_SIZES })
    const page = computed(() => parseIntParam(route.query['page'], 1))
    const size = computed(() => sizeOf(route.query))

    function update(next: (query: LocationQuery) => { page: number; size: number }): Promise<void> {
        return replaceQuery((latest) => {
            const { page: nextPage, size: nextSize } = next(latest)
            return {
                ...withoutKeys(latest, ['page', 'size']),
                ...(nextPage > 1 ? { page: String(nextPage) } : {}),
                ...(nextSize !== DEFAULT_SIZE ? { size: String(nextSize) } : {}),
            }
        })
    }

    function setPage(next: number): Promise<void> {
        return update((latest) => ({ page: next, size: sizeOf(latest) }))
    }

    /** A new page size starts again at the first page. */
    function setSize(next: number): Promise<void> {
        return update(() => ({ page: 1, size: next }))
    }

    return { page, size, setPage, setSize }
}
