import { computed, type MaybeRefOrGetter, toValue } from 'vue'

import { useCategories } from '@/api/hooks/categories'

/**
 * The options of a class select and of the subclass select of `classId` (none while no class is
 * chosen), next to the categories request they come from.
 */
export function useCategoryOptions(classId: MaybeRefOrGetter<number | null>) {
    const categories = useCategories()
    const classItems = computed(() => (categories.data.value ?? []).map(({ id, name }) => ({ title: name, value: id })))
    const subclassItems = computed(() => {
        const selected = categories.data.value?.find(({ id }) => id === toValue(classId))
        return (selected?.subclasses ?? []).map(({ id, name }) => ({ title: name, value: id }))
    })
    return { categories, classItems, subclassItems }
}
