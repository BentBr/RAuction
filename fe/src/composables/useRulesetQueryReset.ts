import { watch } from 'vue'
import { useRoute } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'

import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/** Query keys that belong to one ruleset's lists; a view that adds a list filter adds its key here. */
export const RULESET_SCOPED_QUERY = ['page', 'faction', 'factions', 'variant'] as const

/**
 * Keep the address in step with the chosen ruleset on a ruleset page. When the chosen ruleset
 * changes while the address names another one (the store changed by a path other than the picker,
 * which rewrites the address first), the address takes the new ruleset and drops the given query
 * keys, so the new ruleset starts on its first page with its default faction and an item's default
 * variant. The first selection (nothing was selected before, as on a first visit) keeps the other
 * keys, and an address without a ruleset is left to `useRulesetUrl`, which writes the chosen one.
 */
export function useRulesetQueryReset(keys: readonly string[] = RULESET_SCOPED_QUERY): void {
    const store = useRulesetStore()
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    watch(
        () => store.rulesetKey,
        async (next, previous) => {
            if (next === null || next === previous || route.meta.rulesetScoped !== true) return
            const named = rulesetParam(route.query)
            if (named === null || named === next) return
            await replaceQuery((latest) => ({
                ...(previous === null ? latest : withoutKeys(latest, keys)),
                [RULESET_QUERY]: next,
            }))
        },
    )
}
