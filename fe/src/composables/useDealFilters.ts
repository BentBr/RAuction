import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import type { Faction } from '@/api/types'
import {
    DEAL_QUERY_KEYS,
    type DealField,
    DEAL_FIELD_SPECS,
    MAX_FIELD_LENGTH,
    parseDealSettings,
    validateDealSettings,
} from '@/utils/dealSettings'
import { parseFaction } from '@/utils/faction'

/**
 * The suggested-buys filters, kept in the URL so a link reproduces the view: the faction
 * (`?faction=`, absent means all three houses) and the optional thresholds (absent means the server
 * default). Any change starts again at the first page.
 */
export function useDealFilters() {
    const route = useRoute()
    const router = useRouter()

    const faction = computed<Faction | null>(() => parseFaction(route.query['faction']))
    const settings = computed(() => parseDealSettings(route.query))
    const errors = computed(() => validateDealSettings(settings.value))

    async function write(patch: Record<string, string | null>): Promise<void> {
        const rest = Object.entries(route.query).filter(([key]) => key !== 'page' && !(key in patch))
        const set = Object.entries(patch).filter((entry): entry is [string, string] => entry[1] !== null)
        await router.replace({ query: Object.fromEntries([...rest, ...set]) })
    }

    function setFaction(next: Faction | null): Promise<void> {
        return write({ faction: next })
    }

    /** Set a field to what the user typed (digits only); empty clears it. */
    function setField(field: DealField, raw: string | null): Promise<void> {
        const text = (raw ?? '').replace(/\D/g, '').slice(0, MAX_FIELD_LENGTH)
        return write({ [DEAL_FIELD_SPECS[field].key]: text === '' ? null : text })
    }

    /** Back to the server defaults; the faction stays, it is not a threshold. */
    function resetSettings(): Promise<void> {
        const cleared = Object.fromEntries(DEAL_QUERY_KEYS.map((key) => [key, null]))
        return write(cleared)
    }

    return { faction, settings, errors, setFaction, setField, resetSettings }
}
