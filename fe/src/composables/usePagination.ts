import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { parseIntParam } from '@/utils/query'

export const PAGE_SIZES = [10, 25, 50, 100] as const
const DEFAULT_SIZE = 50

/** Page and page size of a list view, kept in the URL (`?page=2&size=25`). Junk falls back to the defaults. */
export function usePagination() {
    const route = useRoute()
    const router = useRouter()

    const page = computed(() => parseIntParam(route.query['page'], 1))
    const size = computed(() => parseIntParam(route.query['size'], DEFAULT_SIZE, { allowed: PAGE_SIZES }))

    async function update(next: { page: number; size: number }): Promise<void> {
        const rest = { ...route.query }
        delete rest['page']
        delete rest['size']
        await router.replace({
            query: {
                ...rest,
                ...(next.page > 1 ? { page: String(next.page) } : {}),
                ...(next.size !== DEFAULT_SIZE ? { size: String(next.size) } : {}),
            },
        })
    }

    function setPage(next: number): Promise<void> {
        return update({ page: next, size: size.value })
    }

    /** A new page size starts again at the first page. */
    function setSize(next: number): Promise<void> {
        return update({ page: 1, size: next })
    }

    return { page, size, setPage, setSize }
}
