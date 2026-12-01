import { computed, type MaybeRefOrGetter, toValue } from 'vue'
import { useRoute } from 'vue-router'

import type { Faction } from '@/api/types'
import { FACTIONS, parseFaction } from '@/utils/faction'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/**
 * Which house of a ruleset a view shows, kept in the URL (`?faction=horde`). The default is the
 * first faction whose house has listings; a value that is junk or names a house the ruleset does
 * not have falls back to it. A view can name another default with `preferred` (used when that
 * house exists). A choice is always written to the URL, also when it is the default, so it survives
 * a reload and a change of the ruleset's default; it starts again at the first page.
 */
export function useFactionFilter<M extends { faction: Faction; empty: boolean }>(
    markets: MaybeRefOrGetter<readonly M[]>,
    preferred: MaybeRefOrGetter<Faction | null> = null,
) {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const byFaction = computed(() => new Map(toValue(markets).map((market) => [market.faction, market])))
    const available = computed<Faction[]>(() => FACTIONS.filter((faction) => byFaction.value.has(faction)))
    const fallback = computed<Faction | null>(() => {
        const wanted = toValue(preferred)
        if (wanted !== null && byFaction.value.has(wanted)) return wanted
        return FACTIONS.find((faction) => byFaction.value.get(faction)?.empty === false) ?? available.value[0] ?? null
    })
    const faction = computed<Faction | null>(() => {
        const requested = parseFaction(route.query['faction'])
        return requested !== null && byFaction.value.has(requested) ? requested : fallback.value
    })
    const market = computed(() => (faction.value === null ? undefined : byFaction.value.get(faction.value)))

    function setFaction(next: Faction): Promise<void> {
        return replaceQuery((latest) => ({ ...withoutKeys(latest, ['faction', 'page']), faction: next }))
    }

    return { faction, market, available, setFaction }
}
