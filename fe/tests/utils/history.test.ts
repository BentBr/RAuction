import { describe, expect, it } from 'vitest'

import {
    buildHistorySeries,
    hasValue,
    historyFormats,
    HISTORY_RANGES,
    isCurrentUtcDay,
    isPerScan,
    shownRange,
    sumColumn,
    summarizePrices,
} from '@/utils/history'

import { historyPoint, salesPoint } from '../helpers/fixtures'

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
            {},
            'min',
        )
        expect(series.times).toEqual([ms(T1), ms(T2), ms(T3)])
        expect(series.price.alliance).toEqual([100, null, 300])
        expect(series.price.horde).toEqual([null, 200, null])
        expect(series.price.neutral).toEqual([150, 250, 350])
    })

    it('sorts the timestamps of unordered input', () => {
        const series = buildHistorySeries({ alliance: [historyPoint(T3, 3), historyPoint(T1, 1)] }, {}, 'min')
        expect(series.times).toEqual([ms(T1), ms(T3)])
        expect(series.price.alliance).toEqual([1, 3])
    })

    it('takes the median price when asked', () => {
        const series = buildHistorySeries({ alliance: [historyPoint(T1, 100, { median_price: 140 })] }, {}, 'median')
        expect(series.price.alliance).toEqual([140])
    })

    it('puts prices and sales on one axis: the union of the timestamps of both', () => {
        const series = buildHistorySeries(
            { alliance: [historyPoint(T1, 100), historyPoint(T2, 110)] },
            // At T3 the variant sold out: a sales point without a price point.
            { alliance: [salesPoint(T1, 0), salesPoint(T2, 7), salesPoint(T3, 2)], horde: [salesPoint(T2, 1)] },
            'min',
        )
        expect(series.times).toEqual([ms(T1), ms(T2), ms(T3)])
        expect(series.price.alliance).toEqual([100, 110, null])
        expect(series.sold.alliance).toEqual([0, 7, 2])
        expect(series.sold.horde).toEqual([null, 1, null])
        expect(series.sold.neutral).toEqual([null, null, null])
    })

    it('keeps the times of the sales when there is no price at all', () => {
        const series = buildHistorySeries({}, { horde: [salesPoint(T2, 3)] }, 'min')
        expect(series.times).toEqual([ms(T2)])
        expect(series.price.horde).toEqual([null])
        expect(series.sold.horde).toEqual([3])
    })

    it('gives empty columns for no input and for factions that are missing or still loading', () => {
        expect(buildHistorySeries({}, {}, 'min')).toEqual({
            times: [],
            price: { alliance: [], horde: [], neutral: [] },
            sold: { alliance: [], horde: [], neutral: [] },
        })
        const partial = buildHistorySeries({ alliance: undefined, horde: [historyPoint(T1, 5)] }, {}, 'min')
        expect(partial.price.alliance).toEqual([null])
        expect(partial.price.horde).toEqual([5])
    })

    it('ignores a point whose timestamp cannot be read', () => {
        const series = buildHistorySeries(
            { alliance: [historyPoint('not a time', 1), historyPoint(T1, 2)] },
            { alliance: [salesPoint('nor this', 9)] },
            'min',
        )
        expect(series.times).toEqual([ms(T1)])
        expect(series.price.alliance).toEqual([2])
        expect(series.sold.alliance).toEqual([null])
    })
})

describe('history ranges', () => {
    it('are day, week and all', () => {
        expect(HISTORY_RANGES).toEqual(['day', 'week', 'all'])
    })

    it('have a point per scan for day and week and a point per day for all', () => {
        expect(HISTORY_RANGES.map(isPerScan)).toEqual([true, true, false])
    })
})

describe('shownRange', () => {
    it('is the requested range before any answer is there', () => {
        expect(shownRange([], 'day')).toBe('day')
    })

    it('stays the range on screen while the requested one has no answer yet', () => {
        expect(shownRange(['week', 'week'], 'all')).toBe('week')
    })

    it('is the requested range from its first answer on', () => {
        expect(shownRange(['week', 'all', 'week'], 'all')).toBe('all')
    })
})

describe('hasValue', () => {
    const columns = { alliance: [null, 0], horde: [null], neutral: [] }

    it('tells whether any faction has a value', () => {
        expect(hasValue(columns)).toBe(true)
        expect(hasValue({ alliance: [null], horde: [], neutral: [] })).toBe(false)
    })

    it('counts only the values that are accepted', () => {
        expect(hasValue(columns, (value) => value > 0)).toBe(false)
        expect(hasValue({ ...columns, neutral: [3] }, (value) => value > 0)).toBe(true)
    })
})

describe('sumColumn', () => {
    it('sums the values and skips the gaps', () => {
        expect(sumColumn([1, null, 2, 0])).toBe(3)
    })

    it('is null without a value', () => {
        expect(sumColumn([])).toBeNull()
        expect(sumColumn([null])).toBeNull()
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
