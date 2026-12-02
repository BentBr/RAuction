import { FACTIONS, type FactionKey } from './faction'
import { dateFormat } from './locale'

/** The part of a history point the chart reads. */
export interface HistoryPointLike {
    /** RFC 3339 timestamp. */
    at: string
    min_price: number
    median_price: number
    estimated_sold: number | null
}

/** The ranges a price history can be asked for (the contract's `HistoryRange`), shortest first. */
export const HISTORY_RANGES = ['day', 'week', 'month', 'quarter', 'all'] as const
export type HistoryRangeName = (typeof HISTORY_RANGES)[number]
export const DEFAULT_RANGE: HistoryRangeName = 'week'

export const PRICE_METRICS = ['min', 'median'] as const
export type PriceMetric = (typeof PRICE_METRICS)[number]
export const DEFAULT_METRIC: PriceMetric = 'min'
export type FactionSeries<T> = Record<FactionKey, T>
type FactionPoints = Partial<Record<FactionKey, readonly HistoryPointLike[] | undefined>>

/** The three factions' histories on one shared time axis; a faction without a point at a time has `null` there. */
export interface HistorySeries {
    /** Timestamps in milliseconds, oldest first. */
    times: number[]
    price: FactionSeries<(number | null)[]>
    /** Estimated units sold; `null` where the point carries none (no bar). */
    sold: FactionSeries<(number | null)[]>
}

function emptyColumns(): FactionSeries<(number | null)[]> {
    return { alliance: [], horde: [], neutral: [] }
}

/**
 * Merge the histories of the three factions on their timestamps. Every faction is scanned at its
 * own moments, so the axis is the union of all timestamps and a faction has `null` where it has no
 * point. A faction that is missing or empty only gets `null`. Prices are the minimum or the
 * median per point, as chosen.
 */
export function buildHistorySeries(points: FactionPoints, metric: PriceMetric): HistorySeries {
    const parsed = FACTIONS.map((faction) => ({
        faction,
        points: (points[faction] ?? []).map((point) => ({ ...point, time: Date.parse(point.at) })),
    }))
    const times = [...new Set(parsed.flatMap(({ points: list }) => list.map(({ time }) => time)))]
        .filter((time) => !Number.isNaN(time))
        .sort((a, b) => a - b)
    const series: HistorySeries = { times, price: emptyColumns(), sold: emptyColumns() }
    for (const { faction, points: list } of parsed) {
        const byTime = new Map(list.map((point) => [point.time, point]))
        series.price[faction] = times.map((time) => {
            const point = byTime.get(time)
            return point === undefined ? null : metric === 'min' ? point.min_price : point.median_price
        })
        series.sold[faction] = times.map((time) => byTime.get(time)?.estimated_sold ?? null)
    }
    return series
}

const DAY_MS = 86_400_000
const utcDay = (timeMs: number): number => Math.floor(timeMs / DAY_MS)

/**
 * Where the estimated sales of a range come from. Only daily points carry them, so the per-scan
 * ranges read the month of daily points and keep its last days: today and yesterday for a day,
 * the last seven UTC days for a week. A daily range is read as it is (`days` is `null`).
 */
export function soldHistoryPlan(range: HistoryRangeName): { range: HistoryRangeName; days: number | null } {
    switch (range) {
        case 'day':
            return { range: 'month', days: 2 }
        case 'week':
            return { range: 'month', days: 7 }
        default:
            return { range, days: null }
    }
}

/**
 * The points of the last `days` UTC days up to and including the day of `nowMs`, in their order.
 * A day without a point stays absent; a point whose time cannot be read is dropped.
 */
export function lastUtcDays<T extends { at: string }>(points: readonly T[], days: number, nowMs: number): T[] {
    const today = utcDay(nowMs)
    return points.filter((point) => {
        const day = utcDay(Date.parse(point.at))
        return day > today - days && day <= today
    })
}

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
