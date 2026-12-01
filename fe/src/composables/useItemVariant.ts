import { computed, type MaybeRefOrGetter, toValue } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { resolveVariant } from '@/utils/variants'

/**
 * Which variant of an item a page shows, kept in the URL (`?variant=b:5,12742`). A variant the item
 * does not have falls back to the default (the cheapest listed one, the plain item on a tie); the default is not
 * written to the URL. A new choice starts again at the first page.
 */
export function useItemVariant(variants: MaybeRefOrGetter<readonly string[]>) {
    const route = useRoute()
    const router = useRouter()

    const requested = computed(() => {
        const raw = route.query['variant']
        const value = Array.isArray(raw) ? raw[0] : raw
        return typeof value === 'string' ? value : null
    })
    const variant = computed(() => resolveVariant(requested.value, toValue(variants)))

    async function setVariant(next: string): Promise<void> {
        const rest = { ...route.query }
        delete rest['variant']
        delete rest['page']
        const isDefault = next === resolveVariant(null, toValue(variants))
        await router.replace({ query: { ...rest, ...(isDefault ? {} : { variant: next }) } })
    }

    return { variant, setVariant }
}
