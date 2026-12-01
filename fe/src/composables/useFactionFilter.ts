import { computed, type MaybeRefOrGetter, toValue } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import type { Faction, RulesetMarket } from '@/api/types'
import { FACTIONS, parseFaction } from '@/utils/faction'

/**
 * Which house of a ruleset a view shows, kept in the URL (`?faction=horde`). The default is the
 * first faction whose house has listings; a value that is junk or names a house the ruleset does
 * not have falls back to it. A new choice starts again at the first page.
 */
export function useFactionFilter(markets: MaybeRefOrGetter<readonly RulesetMarket[]>) {
    const route = useRoute()
    const router = useRouter()

    const byFaction = computed(() => new Map(toValue(markets).map((market) => [market.faction, market])))
    const available = computed<Faction[]>(() => FACTIONS.filter((faction) => byFaction.value.has(faction)))
    const fallback = computed<Faction | null>(
        () => FACTIONS.find((faction) => byFaction.value.get(faction)?.empty === false) ?? available.value[0] ?? null,
    )
    const faction = computed<Faction | null>(() => {
        const requested = parseFaction(route.query['faction'])
        return requested !== null && byFaction.value.has(requested) ? requested : fallback.value
    })
    const market = computed(() => (faction.value === null ? undefined : byFaction.value.get(faction.value)))

    async function setFaction(next: Faction): Promise<void> {
        const rest = { ...route.query }
        delete rest['faction']
        delete rest['page']
        await router.replace({ query: { ...rest, ...(next === fallback.value ? {} : { faction: next }) } })
    }

    return { faction, market, available, setFaction }
}
