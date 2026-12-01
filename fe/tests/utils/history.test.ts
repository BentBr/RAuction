import { describe, expect, it } from 'vitest'

import { buildHistorySeries, historyFormats, isCurrentUtcDay, summarizePrices } from '@/utils/history'

import { historyPoint } from '../helpers/fixtures'

const T1 = '2026-12-01T00:00:00Z'
const T2 = '2026-12-01T01:00:00Z'
const T3 = '2026-12-01T02:00:00Z'
const ms = (iso: string): number => Date.parse(iso)

describe('buildHistorySeries', () => {
    it('merges the three factions on the union of their timestamps with gaps as null', () => {
        const series = buildHistorySeries(
            {
                alliance: [historyPoint(T1, 100), historyPoint(T3, 300)],
                horde: [historyPoint(T2, 200)],
                neutral: [historyPoint(T1, 150), historyPoint(T2, 250), historyPoint(T3, 350)],
            },
            'min',
        )
        expect(series.times).toEqual([ms(T1), ms(T2), ms(T3)])
        expect(series.price.alliance).toEqual([100, null, 300])
        expect(series.price.horde).toEqual([null, 200, null])
        expect(series.price.neutral).toEqual([150, 250, 350])
    })

    it('sorts the timestamps of unordered input', () => {
        const series = buildHistorySeries({ alliance: [historyPoint(T3, 3), historyPoint(T1, 1)] }, 'min')
        expect(series.times).toEqual([ms(T1), ms(T3)])
        expect(series.price.alliance).toEqual([1, 3])
    })

    it('takes the median price when asked', () => {
        const series = buildHistorySeries({ alliance: [historyPoint(T1, 100, { median_price: 140 })] }, 'median')
        expect(series.price.alliance).toEqual([140])
    })

    it('carries the estimated sold units and null where a point has none', () => {
        const series = buildHistorySeries(
            { alliance: [historyPoint(T1, 100, { estimated_sold: 7 }), historyPoint(T2, 100)] },
            'min',
        )
        expect(series.sold.alliance).toEqual([7, null])
        expect(series.sold.horde).toEqual([null, null])
    })

    it('gives empty columns for no input and for factions that are missing or still loading', () => {
        expect(buildHistorySeries({}, 'min')).toEqual({
            times: [],
            price: { alliance: [], horde: [], neutral: [] },
            sold: { alliance: [], horde: [], neutral: [] },
        })
        const partial = buildHistorySeries({ alliance: undefined, horde: [historyPoint(T1, 5)] }, 'min')
        expect(partial.price.alliance).toEqual([null])
        expect(partial.price.horde).toEqual([5])
    })

    it('ignores a point whose timestamp cannot be read', () => {
        const series = buildHistorySeries({ alliance: [historyPoint('not a time', 1), historyPoint(T1, 2)] }, 'min')
        expect(series.times).toEqual([ms(T1)])
        expect(series.price.alliance).toEqual([2])
    })
})

describe('summarizePrices', () => {
    it('gives the lowest and the latest price', () => {
        expect(summarizePrices([null, 300, 100, null, 200, null])).toEqual({ lowest: 100, latest: 200 })
    })

    it('is null without prices', () => {
        expect(summarizePrices([])).toBeNull()
        expect(summarizePrices([null, null])).toBeNull()
    })
})

describe('historyFormats', () => {
    const midnight = Date.parse('2026-12-01T00:00:00Z')

    it('writes a date without a time in UTC, so the day does not move west of Greenwich', () => {
        const { axis, tooltip } = historyFormats(false)
        expect(axis.resolvedOptions().timeZone).toBe('UTC')
        expect(tooltip.resolvedOptions().timeZone).toBe('UTC')
        expect(axis.format(midnight)).toContain('1')
        expect(tooltip.format(midnight)).toContain('2026')
    })

    it('writes the time of a per-scan point in the browser zone', () => {
        const { axis, tooltip } = historyFormats(true)
        const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
        expect(axis.resolvedOptions().timeZone).toBe(zone)
        expect(tooltip.resolvedOptions().timeZone).toBe(zone)
        expect(tooltip.format(midnight)).toMatch(/\d{1,2}:\d{2}/)
    })
})

describe('isCurrentUtcDay', () => {
    const now = Date.parse('2026-12-02T23:59:59Z')

    it('is true for any time of the UTC day of now', () => {
        expect(isCurrentUtcDay(Date.parse('2026-12-02T00:00:00Z'), now)).toBe(true)
        expect(isCurrentUtcDay(now, now)).toBe(true)
    })

    it('is false for the day before and the day after', () => {
        expect(isCurrentUtcDay(Date.parse('2026-12-01T23:59:59Z'), now)).toBe(false)
        expect(isCurrentUtcDay(Date.parse('2026-12-03T00:00:00Z'), now)).toBe(false)
    })
})
