import { describe, expect, it } from 'vitest'

import { lastUtcDays, soldHistoryPlan } from '@/utils/history'

import { historyPoint } from '../helpers/fixtures'

const NOW = Date.parse('2026-12-10T15:30:00Z')
const day = (date: number) => historyPoint(`2026-12-${String(date).padStart(2, '0')}T00:00:00Z`, 100)
const MONTH = Array.from({ length: 10 }, (_, index) => day(index + 1))

describe('soldHistoryPlan', () => {
    it('reads the per-scan ranges from the month of daily points, cut to two and seven days', () => {
        expect(soldHistoryPlan('day')).toEqual({ range: 'month', days: 2 })
        expect(soldHistoryPlan('week')).toEqual({ range: 'month', days: 7 })
    })

    it('reads a daily range as it is, uncut', () => {
        expect(soldHistoryPlan('month')).toEqual({ range: 'month', days: null })
        expect(soldHistoryPlan('quarter')).toEqual({ range: 'quarter', days: null })
        expect(soldHistoryPlan('all')).toEqual({ range: 'all', days: null })
    })
})

describe('lastUtcDays', () => {
    it('keeps the last seven UTC days, today included', () => {
        expect(lastUtcDays(MONTH, 7, NOW).map((point) => point.at)).toEqual(MONTH.slice(3).map((point) => point.at))
        expect(lastUtcDays(MONTH, 7, NOW)).toHaveLength(7)
    })

    it('keeps yesterday and today for two days', () => {
        expect(lastUtcDays(MONTH, 2, NOW).map((point) => point.at)).toEqual([
            '2026-12-09T00:00:00Z',
            '2026-12-10T00:00:00Z',
        ])
    })

    it('counts days in UTC, whatever the time of day of now', () => {
        const first = Date.parse('2026-12-10T00:00:00Z')
        const last = Date.parse('2026-12-10T23:59:59Z')
        expect(lastUtcDays(MONTH, 2, first)).toHaveLength(2)
        expect(lastUtcDays(MONTH, 2, last)).toHaveLength(2)
    })

    it('adds no point for a day without one', () => {
        const gaps = [day(1), day(5), day(8), day(10)]
        expect(lastUtcDays(gaps, 7, NOW).map((point) => point.at)).toEqual([
            '2026-12-05T00:00:00Z',
            '2026-12-08T00:00:00Z',
            '2026-12-10T00:00:00Z',
        ])
        expect(lastUtcDays(gaps, 2, NOW)).toHaveLength(1)
    })

    it('drops a point after today and one whose time cannot be read', () => {
        const points = [day(10), day(11), historyPoint('not a time', 1)]
        expect(lastUtcDays(points, 7, NOW).map((point) => point.at)).toEqual(['2026-12-10T00:00:00Z'])
    })

    it('gives nothing for no points and does not change its input', () => {
        expect(lastUtcDays([], 7, NOW)).toEqual([])
        const input = [...MONTH]
        lastUtcDays(input, 2, NOW)
        expect(input).toEqual(MONTH)
    })
})
