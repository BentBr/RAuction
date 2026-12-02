import { computed, type MaybeRefOrGetter, toValue } from 'vue'

import { useFactionHistories, useFactionSales } from '@/api/hooks/history'
import type { Faction, HistoryRange, RangedPoints } from '@/api/types'
import { FACTIONS } from '@/utils/faction'
import { buildHistorySeries, isPerScan, type PriceMetric, shownRange } from '@/utils/history'

/** A faction whose request failed, with what it failed with. */
export interface FactionFailure {
    faction: Faction
    error: unknown
}

interface FactionQuery<Point> {
    data: { value: RangedPoints<Point> | undefined }
    isFetching: { value: boolean }
    error: { value: unknown }
    refetch: () => unknown
}
type FactionQueries<Point> = Record<Faction, FactionQuery<Point>>

/** Whether one kind of request is under way, which factions failed, and how to ask a faction again. */
function requestState<Point>(queries: FactionQueries<Point>) {
    return {
        fetching: computed(() => FACTIONS.some((faction) => queries[faction].isFetching.value)),
        failures: computed<FactionFailure[]>(() =>
            FACTIONS.flatMap((faction) => {
                const error = queries[faction].error.value
                return error === null ? [] : [{ faction, error }]
            }),
        ),
        retry: (faction: Faction): void => {
            void queries[faction].refetch()
        },
    }
}

/**
 * The price history and the estimated sales of one item variant in the three auction houses for
 * one range, merged on one time axis. Prices and sales are requests of their own per faction, so
 * each loads and fails by itself: `price` and `sold` carry the state of their three requests.
 * While another range loads, the series stays that of the range before until the first answer of
 * the new range arrives; `perScan` says what a point of the series on screen is.
 */
export function useItemHistory(
    houses: MaybeRefOrGetter<Record<Faction, number | null>>,
    itemId: MaybeRefOrGetter<number>,
    variant: MaybeRefOrGetter<string>,
    range: MaybeRefOrGetter<HistoryRange>,
    metric: MaybeRefOrGetter<PriceMetric>,
) {
    const prices = useFactionHistories(houses, itemId, variant, range)
    const sales = useFactionSales(houses, itemId, variant, range)

    const shown = computed(() =>
        shownRange(
            FACTIONS.flatMap((faction) => [
                ...(prices[faction].data.value === undefined ? [] : [prices[faction].data.value.range]),
                ...(sales[faction].data.value === undefined ? [] : [sales[faction].data.value.range]),
            ]),
            toValue(range),
        ),
    )
    function shownPoints<Point>(queries: FactionQueries<Point>) {
        const of = (faction: Faction) => {
            const data = queries[faction].data.value
            return data?.range === shown.value ? data.points : undefined
        }
        return { alliance: of('alliance'), horde: of('horde'), neutral: of('neutral') }
    }

    return {
        series: computed(() => buildHistorySeries(shownPoints(prices), shownPoints(sales), toValue(metric))),
        perScan: computed(() => isPerScan(shown.value)),
        price: requestState(prices),
        sold: requestState(sales),
    }
}
