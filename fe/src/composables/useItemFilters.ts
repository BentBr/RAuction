import { computed } from 'vue'
import { useRoute } from 'vue-router'

import { useCategories } from '@/api/hooks/categories'
import { useQueryPatch } from './useQueryPatch'
import {
    DEFAULT_FILTERS,
    FILTER_QUERY_KEYS,
    filtersToQuery,
    type ItemFilters,
    parseItemFilters,
} from '@/utils/itemFilters'

/**
 * The item list filters, kept in the URL so a link reproduces the view. Any change starts again at
 * the first page; choosing another class clears the subclass, and a subclass the chosen class does
 * not have is ignored once the classes are loaded.
 */
export function useItemFilters() {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const categories = useCategories()

    // Once the classes are known, a subclass that does not belong to the chosen class is dropped.
    const filters = computed(() => {
        const parsed = parseItemFilters(route.query)
        const selected = categories.data.value?.find(({ id }) => id === parsed.classId)
        const foreign = selected !== undefined && !selected.subclasses.some(({ id }) => id === parsed.subclassId)
        return foreign && parsed.subclassId !== null ? { ...parsed, subclassId: null } : parsed
    })

    function write(change: (latest: ItemFilters) => ItemFilters): Promise<void> {
        return replaceQuery((latest) => {
            const rest = Object.fromEntries(
                Object.entries(latest).filter(([key]) => key !== 'page' && !FILTER_QUERY_KEYS.some((k) => k === key)),
            )
            return { ...rest, ...filtersToQuery(change(parseItemFilters(latest))) }
        })
    }

    function update(patch: Partial<ItemFilters>): Promise<void> {
        return write((latest) => {
            const classChanged = patch.classId !== undefined && patch.classId !== latest.classId
            return { ...latest, ...(classChanged ? { subclassId: null } : {}), ...patch }
        })
    }

    /** Back to the defaults; the sort order stays, it is not a filter. */
    function reset(): Promise<void> {
        return write(({ sort, desc }) => ({ ...DEFAULT_FILTERS, sort, desc }))
    }

    return { filters, update, reset }
}
