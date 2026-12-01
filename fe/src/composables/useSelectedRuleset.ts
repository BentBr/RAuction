import { computed } from 'vue'

import { useRulesets } from '@/api/hooks/rulesets'
import { useActiveRuleset } from './useActiveRuleset'

/** The ruleset the page shows, from the active key and the loaded rulesets. */
export function useSelectedRuleset() {
    const activeRuleset = useActiveRuleset()
    const { data, error, isPending, refetch } = useRulesets()
    const ruleset = computed(() => data.value?.find((candidate) => candidate.key === activeRuleset.value))
    return { ruleset, error, isPending, refetch }
}
