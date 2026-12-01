import { type RouteLocationRaw, useRouter } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY } from '@/utils/rulesetParam'

/**
 * Builds the location of a link to a page of the app: a ruleset page gets the chosen ruleset in
 * its query, so the link keeps it when it is opened in a new tab or its address is copied. Other
 * pages, a location that already names a ruleset and a visit without a chosen ruleset stay as they
 * are. Call it in a template: it reads the chosen ruleset when the link renders.
 */
export function useRulesetTo() {
    const router = useRouter()
    const store = useRulesetStore()

    return function rulesetTo(to: RouteLocationRaw): RouteLocationRaw {
        const key = store.rulesetKey
        if (key === null) return to
        const resolved = router.resolve(to)
        if (resolved.meta.rulesetScoped !== true || RULESET_QUERY in resolved.query) return to
        return { path: resolved.path, query: { ...resolved.query, [RULESET_QUERY]: key }, hash: resolved.hash }
    }
}
