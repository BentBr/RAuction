import { computed, type MaybeRefOrGetter, shallowRef, toValue, watchEffect } from 'vue'

import { useFactionHistories, useFactionSales } from '@/api/hooks/history'
import { selectionKey } from '@/api/keepPrevious'
import type { Faction, HistoryPoint, HistoryRange, RangedPoints, SalesPoint } from '@/api/types'
import { FACTIONS } from '@/utils/faction'
import { buildHistorySeries, isPerScan, type PriceMetric } from '@/utils/history'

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

type FactionPoints<Point> = Record<Faction, Point[] | undefined>

/** The points on screen: those of one range of one item variant in the three houses. */
interface Drawn {
    selection: string
    range: HistoryRange
    prices: FactionPoints<HistoryPoint>
    sales: FactionPoints<SalesPoint>
}

/** Whether one kind of request is under way, which factions failed, and how to ask a faction again. */
function requestState<Point>(queries: FactionQueries<Point>, holding: { value: boolean }) {
    return {
        fetching: computed(() => holding.value || FACTIONS.some((faction) => queries[faction].isFetching.value)),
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
 *
 * A change of range switches both charts at once. While requests of the new range are under way,
 * the series stays that of the range before, whole, and both kinds count as fetching; once every
 * request has answered or failed, the series is that of the new range. So the two charts never
 * show different ranges, and no chart and no faction goes blank in between. `perScan` says what a
 * point of the series on screen is. Another item, variant or house starts anew.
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

    /** The answers of the requested range that are there. */
    function answered<Point>(queries: FactionQueries<Point>): FactionPoints<Point> {
        const of = (faction: Faction) => {
            const data = queries[faction].data.value
            return data?.range === toValue(range) ? data.points : undefined
        }
        return { alliance: of('alliance'), horde: of('horde'), neutral: of('neutral') }
    }
    const live = computed<Drawn>(() => ({
        selection: selectionKey(toValue(houses), toValue(itemId), toValue(variant)),
        range: toValue(range),
        prices: answered(prices),
        sales: answered(sales),
    }))
    /**
     * Whether a request of the requested range has neither answered nor failed yet. A house that
     * does not exist is not asked. This reads the answers themselves and not the fetching flags,
     * which follow a change of range a moment later.
     */
    function waiting<Point>(queries: FactionQueries<Point>): boolean {
        return FACTIONS.some((faction) => {
            const query = queries[faction]
            return (
                toValue(houses)[faction] !== null &&
                query.error.value === null &&
                query.data.value?.range !== toValue(range)
            )
        })
    }

    const drawn = shallowRef<Drawn>(live.value)
    const hasPoints = (points: FactionPoints<unknown>): boolean =>
        FACTIONS.some((faction) => (points[faction]?.length ?? 0) > 0)
    // The points of the range before stay while the new range is not complete.
    const holding = computed(
        () =>
            drawn.value.selection === live.value.selection &&
            drawn.value.range !== live.value.range &&
            (hasPoints(drawn.value.prices) || hasPoints(drawn.value.sales)) &&
            (waiting(prices) || waiting(sales)),
    )
    watchEffect(
        () => {
            if (!holding.value) drawn.value = live.value
        },
        { flush: 'sync' },
    )
    const shown = computed(() => (holding.value ? drawn.value : live.value))

    return {
        series: computed(() => buildHistorySeries(shown.value.prices, shown.value.sales, toValue(metric))),
        perScan: computed(() => isPerScan(shown.value.range)),
        price: requestState(prices, holding),
        sold: requestState(sales, holding),
    }
}
