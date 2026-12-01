import { describe, expect, it } from 'vitest'

import { formatDateTime, formatRelative } from '@/utils/time'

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
