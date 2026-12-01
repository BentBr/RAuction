import { afterEach, describe, expect, it, vi } from 'vitest'

import { formatCount } from '@/utils/number'

describe('formatCount', () => {
    afterEach(() => {
        vi.restoreAllMocks()
    })

    it('groups thousands in the browser locale, as dates and times do', () => {
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-DE')
        expect(formatCount(1234567)).toBe('1.234.567')
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('en-GB')
        expect(formatCount(1234567)).toBe('1,234,567')
    })

    it('falls back to the default locale when the browser names none', () => {
        vi.spyOn(navigator, 'language', 'get').mockReturnValue('')
        expect(formatCount(1500)).toMatch(/^1\D?500$/)
    })
})
