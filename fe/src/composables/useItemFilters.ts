import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import {
    DEFAULT_FILTERS,
    FILTER_QUERY_KEYS,
    filtersToQuery,
    type ItemFilters,
    parseItemFilters,
} from '@/utils/itemFilters'

/**
 * The item list filters, kept in the URL so a link reproduces the view. Any change starts again at
 * the first page; choosing another class clears the subclass.
 */
export function useItemFilters() {
    const route = useRoute()
    const router = useRouter()

    const filters = computed(() => parseItemFilters(route.query))

    async function write(next: ItemFilters): Promise<void> {
        const rest = Object.fromEntries(
            Object.entries(route.query).filter(([key]) => key !== 'page' && !FILTER_QUERY_KEYS.some((k) => k === key)),
        )
        await router.replace({ query: { ...rest, ...filtersToQuery(next) } })
    }

    function update(patch: Partial<ItemFilters>): Promise<void> {
        const classChanged = patch.classId !== undefined && patch.classId !== filters.value.classId
        return write({ ...filters.value, ...(classChanged ? { subclassId: null } : {}), ...patch })
    }

    /** Back to the defaults; the sort order stays, it is not a filter. */
    function reset(): Promise<void> {
        const { sort, desc } = filters.value
        return write({ ...DEFAULT_FILTERS, sort, desc })
    }

    return { filters, update, reset }
}
