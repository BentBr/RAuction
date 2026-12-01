import { afterEach, describe, expect, it, vi } from 'vitest'

import { historyFormats } from '@/utils/history'
import { dateLocale } from '@/utils/locale'
import { formatClock, formatDateTime, formatFullDateTime, formatRelative, hoursAndMinutes } from '@/utils/time'

const NOW = Date.parse('2026-12-01T12:00:00Z')

describe('formatRelative', () => {
    it.each([
        ['2026-12-01T11:55:00Z', '5 minutes ago'],
        ['2026-12-01T09:00:00Z', '3 hours ago'],
        ['2026-11-29T12:00:00Z', '2 days ago'],
        ['2026-12-01T11:59:30Z', '30 seconds ago'],
        ['2026-12-01T12:10:00Z', 'in 10 minutes'],
    ])('describes %s', (iso, expected) => {
        expect(formatRelative(iso, NOW)).toBe(expected)
    })
})

describe('formatDateTime', () => {
    it('includes the day and the time', () => {
        expect(formatDateTime('2026-12-01T12:00:00Z')).toMatch(/2026/)
        expect(formatDateTime('2026-12-01T12:00:00Z')).toMatch(/\d{2}:\d{2}/)
    })
})

const BERLIN = { locale: 'en-GB', timeZone: 'Europe/Berlin' }

describe('formatClock', () => {
    it('shows the time alone on the day of now, in the given zone', () => {
        expect(formatClock('2026-12-01T12:20:00Z', NOW, BERLIN)).toBe('13:20')
        expect(formatClock('2026-12-01T12:20:00Z', NOW, { locale: 'en-US', timeZone: 'UTC' })).toBe('12:20 PM')
    })

    it('adds a short date on another day', () => {
        expect(formatClock('2026-11-28T12:20:00Z', NOW, BERLIN)).toBe('28 Nov, 13:20')
    })

    it('judges the day in the given zone, not in UTC', () => {
        // 23:30 UTC is already the next day in Berlin, so it is not today for a viewer whose now is 12:00 UTC.
        expect(formatClock('2026-12-01T23:30:00Z', NOW, BERLIN)).toBe('2 Dec, 0:30')
    })
})

describe('formatFullDateTime', () => {
    it('has the weekday, the full date and the time zone', () => {
        expect(formatFullDateTime('2026-12-01T12:00:00Z', BERLIN)).toBe('Tuesday, 1 December 2026 at 13:00:00 CET')
    })
})

describe('hoursAndMinutes', () => {
    it.each([
        [12 * 60_000, { hours: 0, minutes: 12 }],
        [65 * 60_000, { hours: 1, minutes: 5 }],
        [60 * 60_000, { hours: 1, minutes: 0 }],
        [29_000, { hours: 0, minutes: 0 }],
        [-5 * 60_000, { hours: 0, minutes: 0 }],
    ])('splits %i ms', (ms, expected) => {
        expect(hoursAndMinutes(ms)).toEqual(expected)
    })
})

describe('locale of dates and times', () => {
    afterEach(() => {
        vi.restoreAllMocks()
    })

    it('uses the browser locale for tables and charts alike', () => {
        const iso = '2026-12-01T12:00:00Z'
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-DE')
        expect(formatDateTime(iso)).toContain('01.12.2026')
        expect(historyFormats(false).tooltip.format(Date.parse(iso))).toContain('01.12.2026')
        expect(historyFormats(true).axis.format(Date.parse(iso))).toContain('Dez')
        expect(formatRelative('2026-12-01T11:55:00Z', NOW)).toBe('vor 5 Minuten')
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('en-US')
        expect(formatDateTime(iso)).toContain('Dec 1, 2026')
        expect(historyFormats(false).tooltip.format(Date.parse(iso))).toContain('Dec 1, 2026')
    })

    it('falls back to the runtime default without a browser locale', () => {
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('')
        expect(dateLocale()).toBeUndefined()
        expect(formatDateTime('2026-12-01T12:00:00Z')).toMatch(/2026/)
    })
})
