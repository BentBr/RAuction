import { watch } from 'vue'
import { useRoute } from 'vue-router'

import { useRulesets } from '@/api/hooks/rulesets'
import { hasListings } from '@/api/rulesetListings'
import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

import { useQueryPatch } from './useQueryPatch'

/**
 * Keep the chosen ruleset and the address in step on a ruleset page, once the ruleset list has
 * loaded (nothing is read or applied before). A selectable ruleset named by the address wins and is
 * stored, which also covers a deep link and back/forward. Without one, or with one that is unknown
 * or has no listings, the stored ruleset (else the first selectable one) is written into the
 * address without a new history entry; when the address named one, the store's `replacedBy` holds
 * the name of the ruleset shown instead. Pages without a ruleset in their address are left alone.
 */
export function useRulesetUrl(): void {
    const store = useRulesetStore()
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()
    const { data } = useRulesets()

    watch(
        [data, () => route.meta.rulesetScoped === true, () => route.query[RULESET_QUERY]],
        async ([list, scoped]) => {
            if (!scoped) {
                store.replacedBy = null
                return
            }
            if (list === undefined) return
            store.reconcile(list)
            const offered = list.filter(hasListings)
            const requested = rulesetParam(route.query)
            const wanted = offered.find((ruleset) => ruleset.key === requested)
            if (wanted !== undefined) {
                if (store.rulesetKey !== wanted.key) store.setRuleset(wanted.key)
                return
            }
            const fallback = offered.find((ruleset) => ruleset.key === store.rulesetKey)
            if (fallback === undefined) return
            if (RULESET_QUERY in route.query) store.replacedBy = fallback.name
            await replaceQuery((latest) => ({ ...latest, [RULESET_QUERY]: fallback.key }))
        },
        { immediate: true },
    )
}
