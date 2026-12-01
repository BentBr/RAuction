import { defineStore } from 'pinia'
import { ref } from 'vue'

import type { Ruleset } from '@/api/types'
import { readStorage, writeStorage } from '@/utils/safeStorage'
import { hasListings } from '@/api/rulesetListings'

const STORAGE_KEY = 'rauction.ruleset'

function readStoredRuleset(): string | null {
    const raw = readStorage(STORAGE_KEY)
    return raw !== null && raw !== '' ? raw : null
}

/** The selected game ruleset, kept across visits. Server data stays in the query cache. */
export const useRulesetStore = defineStore('ruleset', () => {
    const rulesetKey = ref<string | null>(readStoredRuleset())
    /**
     * Key of the ruleset shown instead of the one a link named, until the notice is dismissed or
     * the selection moves to another ruleset.
     */
    const replacedBy = ref<string | null>(null)

    function setRuleset(key: string): void {
        if (key !== replacedBy.value) replacedBy.value = null
        rulesetKey.value = key
        writeStorage(STORAGE_KEY, key)
    }

    /**
     * Keep the selection while its ruleset is still listed with listings, otherwise fall back to the
     * first ruleset that has some. A stored key nobody lists is dropped.
     */
    function reconcile(rulesets: readonly Ruleset[]): void {
        const offered = rulesets.filter(hasListings)
        if (offered.some((ruleset) => ruleset.key === rulesetKey.value)) return
        const first = offered[0]
        if (first === undefined) {
            rulesetKey.value = null
            return
        }
        setRuleset(first.key)
    }

    return { rulesetKey, replacedBy, setRuleset, reconcile }
})
