import { useRoute, useRouter } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'

import { RULESET_SCOPED_QUERY } from './useRulesetQueryReset'

/**
 * Choose a game ruleset the way a user does. The keys of the old ruleset's lists (page, faction,
 * variant) leave the URL first and the ruleset changes after, so no request ever pairs the new
 * ruleset with the old page. The first selection (nothing chosen before) and a URL without such
 * keys change the ruleset at once.
 */
export function useRulesetChoice() {
    const store = useRulesetStore()
    const route = useRoute()
    const router = useRouter()

    return async function chooseRuleset(key: string): Promise<void> {
        const scoped = RULESET_SCOPED_QUERY.some((name) => name in route.query)
        if (store.rulesetKey === null || key === store.rulesetKey || !scoped) {
            store.setRuleset(key)
            return
        }
        const query = Object.fromEntries(
            Object.entries(route.query).filter(
                ([name]) => !RULESET_SCOPED_QUERY.some((scopedName) => scopedName === name),
            ),
        )
        await router.replace({ query })
        store.setRuleset(key)
    }
}
