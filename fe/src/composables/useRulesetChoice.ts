import { useRoute } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

import { useQueryPatch, withoutKeys } from './useQueryPatch'
import { RULESET_SCOPED_QUERY } from './useRulesetQueryReset'

/**
 * Choose a game ruleset the way a user does. On a ruleset page the address changes first: it takes
 * the new `ruleset` and drops the keys of the old ruleset's lists (page, faction, factions,
 * variant), so no request ever pairs the new ruleset with the old page; the store (and the browser
 * storage) follow in the same step; any choice also removes the notice about an unavailable linked
 * ruleset. The first selection (nothing chosen before) keeps the other keys. A page without a
 * ruleset in its address (health) only changes the store.
 */
export function useRulesetChoice() {
    const store = useRulesetStore()
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    return async function chooseRuleset(key: string): Promise<void> {
        store.replacedBy = null
        if (route.meta.rulesetScoped !== true) {
            store.setRuleset(key)
            return
        }
        const first = store.rulesetKey === null
        if (!first && key === store.rulesetKey && rulesetParam(route.query) === key) return
        await replaceQuery((latest) => ({
            ...(first ? latest : withoutKeys(latest, RULESET_SCOPED_QUERY)),
            [RULESET_QUERY]: key,
        }))
        store.setRuleset(key)
    }
}
