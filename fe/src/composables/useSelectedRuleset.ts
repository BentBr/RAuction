import { computed } from 'vue'

import { useRulesets } from '@/api/hooks/rulesets'
import { useRulesetStore } from '@/stores/ruleset'

/** The ruleset the user picked, from the stored key and the loaded rulesets. */
export function useSelectedRuleset() {
    const store = useRulesetStore()
    const { data, error, isPending, refetch } = useRulesets()
    const ruleset = computed(() => data.value?.find((candidate) => candidate.key === store.rulesetKey))
    return { ruleset, error, isPending, refetch }
}
