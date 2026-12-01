import { START_LOCATION, type Router } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

/**
 * Carry the ruleset through in-app navigation: a ruleset page entered without a `ruleset` query
 * gets the one of the ruleset page being left (its address may name a ruleset the store has not
 * taken over yet, before the list loaded), else the chosen one. The first navigation of a visit is
 * left alone, because the stored key is not checked against the ruleset list yet; the page writes
 * the validated one itself.
 */
export function addRulesetGuard(router: Router): void {
    router.beforeEach((to, from) => {
        if (from === START_LOCATION || to.meta.rulesetScoped !== true || RULESET_QUERY in to.query) return true
        const left = from.meta.rulesetScoped === true ? rulesetParam(from.query) : null
        const key = left ?? useRulesetStore().rulesetKey
        if (key === null) return true
        return { path: to.path, query: { ...to.query, [RULESET_QUERY]: key }, hash: to.hash }
    })
}
