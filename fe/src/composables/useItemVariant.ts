import { computed, type MaybeRefOrGetter, toValue, watch } from 'vue'
import { useRoute } from 'vue-router'

import { normalizeVariantKey } from '@/utils/variantKey'
import { resolveVariant } from '@/utils/variants'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/**
 * Which variant of an item a page shows, kept in the URL (`?variant=b:5,12742`). A variant the item
 * does not have falls back to `fallback`. Every choice is written to the URL, also the one that equals
 * the default, so a reload or a shared link shows the same variant. A new choice starts again at the first page.
 * A key in the old form (with modifier parts) is rewritten to the current one in the URL; a key that
 * then is empty means the plain item, which the default shows, so the parameter is dropped.
 */
export function useItemVariant(variants: MaybeRefOrGetter<readonly string[]>, fallback: MaybeRefOrGetter<string>) {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const requested = computed(() => {
        const raw = route.query['variant']
        const value = Array.isArray(raw) ? raw[0] : raw
        return typeof value === 'string' ? value : null
    })
    watch(
        requested,
        (key) => {
            if (key === null || key === '') return
            const normalized = normalizeVariantKey(key)
            if (normalized === key) return
            void replaceQuery((latest) =>
                normalized === '' ? withoutKeys(latest, ['variant']) : { ...latest, variant: normalized },
            )
        },
        { immediate: true },
    )
    const variant = computed(() => resolveVariant(requested.value, toValue(variants), toValue(fallback)))

    function setVariant(next: string): Promise<void> {
        return replaceQuery((latest) => ({ ...withoutKeys(latest, ['variant', 'page']), variant: next }))
    }

    return { variant, setVariant }
}
