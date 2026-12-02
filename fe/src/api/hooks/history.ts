import { useQuery } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { client } from '../client'
import { keepPreviousWhileSame, selectionKey } from '../keepPrevious'
import type { Faction, HistoryPoint, HistoryRange, RangedPoints, SalesPoint } from '../types'
import { unwrap } from '../unwrap'

/** What a history request of one market names: the house and item in the path, variant and range in the query. */
interface SeriesParams {
    path: { house_id: number; item_id: number }
    query: { variant: string; range: HistoryRange }
}
type Fetch<Point> = (params: SeriesParams) => Promise<Point[]>

const fetchHistory: Fetch<HistoryPoint> = async (params) =>
    (await unwrap(client.GET('/api/v1/markets/{house_id}/items/{item_id}/history', { params }))).data
const fetchSales: Fetch<SalesPoint> = async (params) =>
    (await unwrap(client.GET('/api/v1/markets/{house_id}/items/{item_id}/sales', { params }))).data

/**
 * The points of one history route for an item variant in a market, oldest point first, with the
 * range they belong to; idle without a market. A change of range keeps the previous range's points
 * (and their range) on screen until the new ones arrive; another market, item or variant does not.
 */
function useRangedPoints<Point>(
    name: string,
    fetch: Fetch<Point>,
    houseId: MaybeRefOrGetter<number | null>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    range: MaybeRefOrGetter<HistoryRange>,
) {
    return useQuery(() => {
        const house = toValue(houseId)
        const item = toValue(itemId)
        const variantKey = toValue(variant)
        const rangeName = toValue(range)
        const selection = selectionKey(house, item, variantKey)
        return {
            queryKey: [name, selection, rangeName],
            enabled: house !== null,
            placeholderData: keepPreviousWhileSame<RangedPoints<Point>>(selection),
            queryFn: async (): Promise<RangedPoints<Point>> => {
                if (house === null) throw new Error('no market selected')
                const points = await fetch({
                    path: { house_id: house, item_id: item },
                    query: { variant: variantKey, range: rangeName },
                })
                return { range: rangeName, points }
            },
        }
    })
}

/** One history route for each of the three houses of a ruleset: every faction is a query of its own. */
function perFaction<Point>(name: string, fetch: Fetch<Point>) {
    return (
        houses: MaybeRefOrGetter<Record<Faction, number | null>>,
        itemId: MaybeRefOrGetter<number>,
        variant: MaybeRefOrGetter<string>,
        range: MaybeRefOrGetter<HistoryRange>,
    ) => {
        const of = (faction: Faction) =>
            useRangedPoints(name, fetch, () => toValue(houses)[faction], itemId, variant, range)
        return { alliance: of('alliance'), horde: of('horde'), neutral: of('neutral') }
    }
}

/**
 * The price history of an item variant in each of the three houses of a ruleset. Every faction is
 * a query of its own, so one can fail or load while the others are shown.
 */
export const useFactionHistories = perFaction('history', fetchHistory)

/**
 * The estimated units sold of an item variant in each of the three houses of a ruleset, for the
 * same ranges as the price history and likewise a query per faction.
 */
export const useFactionSales = perFaction('sales', fetchSales)
