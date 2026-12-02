import { FACTIONS, type FactionKey } from './faction'
import { dateFormat } from './locale'

/** The part of a price point the chart reads. */
export interface PricePointLike {
    /** RFC 3339 timestamp. */
    at: string
    min_price: number
    median_price: number
}

/** The part of a sales point the chart reads. */
export interface SalesPointLike {
    /** RFC 3339 timestamp. */
    at: string
    estimated_sold: number
}

/** The ranges a history can be asked for (the contract's `HistoryRange`), shortest first. */
export const HISTORY_RANGES = ['day', 'week', 'all'] as const
export type HistoryRangeName = (typeof HISTORY_RANGES)[number]
export const DEFAULT_RANGE: HistoryRangeName = 'week'

export const PRICE_METRICS = ['min', 'median'] as const
export type PriceMetric = (typeof PRICE_METRICS)[number]
export const DEFAULT_METRIC: PriceMetric = 'min'
export type FactionSeries<T> = Record<FactionKey, T>
type FactionPoints<Point> = Partial<Record<FactionKey, readonly Point[] | undefined>>

/**
 * The prices and the estimated sales of the three factions on one shared time axis; a faction
 * without a value at a time has `null` there.
 */
export interface HistorySeries {
    /** Timestamps in milliseconds, oldest first. */
    times: number[]
    price: FactionSeries<(number | null)[]>
    /** Estimated units sold per point. */
    sold: FactionSeries<(number | null)[]>
}

/** Whether the points of a range are one per scan (with a time of day) and not one per UTC day. */
export function isPerScan(range: HistoryRangeName): boolean {
    return range !== 'all'
}

/**
 * The range the charts draw. While another range loads, the answers on screen are still those of
 * the range before: that one is drawn until the first answer of the requested range is there, so
 * points per scan and points per day never share an axis.
 */
export function shownRange(loaded: readonly HistoryRangeName[], requested: HistoryRangeName): HistoryRangeName {
    return loaded.includes(requested) ? requested : (loaded[0] ?? requested)
}

/** The points by their time in ms; a point whose time cannot be read is dropped. */
function byTime<Point extends { at: string }>(points: readonly Point[] | undefined): Map<number, Point> {
    const map = new Map<number, Point>()
    for (const point of points ?? []) {
        const time = Date.parse(point.at)
        if (!Number.isNaN(time)) map.set(time, point)
    }
    return map
}

/**
 * Merge the price points and the sales points of the three factions on their timestamps. Every
 * faction is scanned at its own moments, and a scan in which a variant sold out has a sales point
 * but no price point, so the axis is the union of all timestamps of both kinds: the price chart
 * and the sold chart then line up point for point. A value that is missing at a time is `null`.
 * Prices are the minimum or the median per point, as chosen.
 */
export function buildHistorySeries(
    prices: FactionPoints<PricePointLike>,
    sales: FactionPoints<SalesPointLike>,
    metric: PriceMetric,
): HistorySeries {
    const parsed = FACTIONS.map((faction) => ({
        faction,
        prices: byTime(prices[faction]),
        sales: byTime(sales[faction]),
    }))
    const times = [...new Set(parsed.flatMap((entry) => [...entry.prices.keys(), ...entry.sales.keys()]))].sort(
        (a, b) => a - b,
    )
    const series: HistorySeries = {
        times,
        price: { alliance: [], horde: [], neutral: [] },
        sold: { alliance: [], horde: [], neutral: [] },
    }
    for (const entry of parsed) {
        series.price[entry.faction] = times.map((time) => {
            const point = entry.prices.get(time)
            return point === undefined ? null : metric === 'min' ? point.min_price : point.median_price
        })
        series.sold[entry.faction] = times.map((time) => entry.sales.get(time)?.estimated_sold ?? null)
    }
    return series
}

/** Whether any faction has a value in these columns that `counts` accepts. */
export function hasValue(
    columns: FactionSeries<(number | null)[]>,
    counts: (value: number) => boolean = () => true,
): boolean {
    return FACTIONS.some((faction) => columns[faction].some((value) => value !== null && counts(value)))
}

/** The sum of a column; `null` when it has no value. */
export function sumColumn(values: readonly (number | null)[]): number | null {
    const present = values.filter((value): value is number => value !== null)
    return present.length === 0 ? null : present.reduce((sum, value) => sum + value, 0)
}

const DAY_MS = 86_400_000
const utcDay = (timeMs: number): number => Math.floor(timeMs / DAY_MS)

/** Whether a time (ms) lies on the same UTC day as `nowMs`: the day whose figures are still incomplete. */
export function isCurrentUtcDay(timeMs: number, nowMs: number): boolean {
    return utcDay(timeMs) === utcDay(nowMs)
}

/** The lowest and the latest price of a column; `null` when it has no price. */
export function summarizePrices(prices: readonly (number | null)[]): { lowest: number; latest: number } | null {
    const present = prices.filter((price): price is number => price !== null)
    const latest = present.at(-1)
    return latest === undefined ? null : { lowest: Math.min(...present), latest }
}

/**
 * How times read on the chart axis and in tooltips. Daily points sit at midnight UTC, so a date
 * without a time is written in UTC (a viewer west of Greenwich would otherwise see the day before);
 * per-scan points carry a time and use the browser's zone.
 */
export function historyFormats(withTime: boolean): { tooltip: Intl.DateTimeFormat; axis: Intl.DateTimeFormat } {
    return withTime
        ? {
              tooltip: dateFormat({ dateStyle: 'medium', timeStyle: 'short' }),
              axis: dateFormat({
                  day: 'numeric',
                  month: 'short',
                  hour: '2-digit',
                  minute: '2-digit',
              }),
          }
        : {
              tooltip: dateFormat({ dateStyle: 'medium', timeZone: 'UTC' }),
              axis: dateFormat({ day: 'numeric', month: 'short', timeZone: 'UTC' }),
          }
}
