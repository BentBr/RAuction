import { watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'

/** Query keys that belong to one ruleset's lists; a view that adds a list filter adds its key here. */
export const RULESET_SCOPED_QUERY = ['page', 'faction', 'variant'] as const

/**
 * Drop the given query keys from the URL when the user changes the ruleset, so the new ruleset
 * starts on its first page with its default faction and an item's default variant. The first selection (nothing was selected
 * before, as on a first visit) keeps the URL as it is. A user's choice in the picker goes through
 * `useRulesetChoice`, which clears the URL before the ruleset changes; this watcher covers any other
 * change of the key.
 */
export function useRulesetQueryReset(keys: readonly string[] = RULESET_SCOPED_QUERY): void {
    const store = useRulesetStore()
    const route = useRoute()
    const router = useRouter()

    watch(
        () => store.rulesetKey,
        async (next, previous) => {
            if (previous === null || next === previous) return
            if (!keys.some((key) => key in route.query)) return
            const query = Object.fromEntries(Object.entries(route.query).filter(([key]) => !keys.includes(key)))
            await router.replace({ query })
        },
    )
}
