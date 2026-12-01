import { watch } from 'vue'
import { useRoute } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'

import { rulesetParam } from '@/utils/rulesetParam'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/** Query keys that belong to one ruleset's lists; a view that adds a list filter adds its key here. */
export const RULESET_SCOPED_QUERY = ['page', 'faction', 'factions', 'variant'] as const

/**
 * Drop the given query keys from the URL when the user changes the ruleset, so the new ruleset
 * starts on its first page with its default faction and an item's default variant. The first
 * selection (nothing was selected before, as on a first visit) keeps the URL as it is, and so does
 * an address that already names the new ruleset (a deep link, back or forward): its other keys
 * belong to it. A user's choice in the picker goes through `useRulesetChoice`, which rewrites the URL before the ruleset changes; this
 * watcher covers any other change of the key.
 */
export function useRulesetQueryReset(keys: readonly string[] = RULESET_SCOPED_QUERY): void {
    const store = useRulesetStore()
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    watch(
        () => store.rulesetKey,
        async (next, previous) => {
            if (previous === null || next === previous || rulesetParam(route.query) === next) return
            if (!keys.some((key) => key in route.query)) return
            await replaceQuery((latest) => withoutKeys(latest, keys))
        },
    )
}
