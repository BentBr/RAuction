import { type RouteLocationRaw, useRoute, useRouter } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

/**
 * Builds the location of a link to a page of the app: a ruleset page gets the chosen ruleset in
 * its query, so the link keeps it when it is opened in a new tab or its address is copied. Other
 * pages, a location that already names a ruleset and a visit without a chosen ruleset stay as they
 * are. On a ruleset page the ruleset of the current address wins (it may not be taken over by the
 * store yet while the list loads), else the chosen one, as in the navigation guard. Call it in a
 * template: it reads them when the link renders.
 */
export function useRulesetTo() {
    const router = useRouter()
    const route = useRoute()
    const store = useRulesetStore()

    return function rulesetTo(to: RouteLocationRaw): RouteLocationRaw {
        const key = (route.meta.rulesetScoped === true ? rulesetParam(route.query) : null) ?? store.rulesetKey
        if (key === null) return to
        const resolved = router.resolve(to)
        if (resolved.meta.rulesetScoped !== true || RULESET_QUERY in resolved.query) return to
        return { path: resolved.path, query: { ...resolved.query, [RULESET_QUERY]: key }, hash: resolved.hash }
    }
}
