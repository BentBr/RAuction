import { computed } from 'vue'
import { useRoute } from 'vue-router'

import { useRulesetStore } from '@/stores/ruleset'
import { rulesetParam } from '@/utils/rulesetParam'

/**
 * The ruleset a ruleset page may show: the chosen one once the address names it too, else `null`.
 * While the two differ (a deep link or back/forward before the list has loaded and been checked)
 * nothing is requested for either.
 */
export function useActiveRuleset() {
    const store = useRulesetStore()
    const route = useRoute()
    return computed(() => (rulesetParam(route.query) === store.rulesetKey ? store.rulesetKey : null))
}
