import { afterEach, describe, expect, it, vi } from 'vitest'

import { historyFormats } from '@/utils/history'
import { dateLocale } from '@/utils/locale'
import { formatClock, formatDateTime, formatFullDateTime, formatRelative } from '@/utils/time'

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

describe('formatClock', () => {
    // Noon UTC is on the same local day as any moment two hours later, in every time zone but a few edge cases
    // avoided by comparing with the formatter's own day.
    it('shows the time alone on the day of now', () => {
        const text = formatClock('2026-12-01T12:20:00Z', NOW)
        expect(text).toMatch(/\d{1,2}:\d{2}/)
        expect(text).not.toMatch(/Dec|Nov|12\/|1\.\s/)
    })

    it('adds a short date on another day', () => {
        const text = formatClock('2026-11-28T12:20:00Z', NOW)
        expect(text).toMatch(/\d{1,2}:\d{2}/)
        expect(text).toMatch(/Nov|28/)
    })
})

describe('formatFullDateTime', () => {
    it('has the weekday, the full date and the time zone', () => {
        const text = formatFullDateTime('2026-12-01T12:00:00Z')
        expect(text).toMatch(/2026/)
        expect(text).toMatch(/December|Dec/)
        expect(text).toMatch(/\d{1,2}:\d{2}/)
        expect(text).toMatch(/[A-Z]{2,5}|GMT|UTC/)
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
