import { computed } from 'vue'
import { useRoute } from 'vue-router'

import { parseChoiceParam } from '@/utils/query'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/**
 * One choice among `choices` kept in the URL query under `key`. The default is not written (the key
 * is absent), and junk falls back to the default.
 */
export function useChoiceParam<T extends string>(key: string, choices: readonly T[], fallback: T) {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const value = computed<T>(() => parseChoiceParam(route.query[key], choices) ?? fallback)

    function set(next: T): Promise<void> {
        return replaceQuery((latest) => ({
            ...withoutKeys(latest, [key]),
            ...(next === fallback ? {} : { [key]: next }),
        }))
    }

    return { value, set }
}
