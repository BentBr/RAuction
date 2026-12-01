import { describe, expect, it } from 'vitest'

import { sanitizeDigits } from '@/utils/digits'

describe('sanitizeDigits', () => {
    it('keeps the digits and cuts to the length', () => {
        expect(sanitizeDigits('1x2-3.4', 3)).toBe('123')
        expect(sanitizeDigits('abc', 3)).toBe('')
    })

    it('reads a cleared field as empty', () => {
        expect(sanitizeDigits(null, 3)).toBe('')
        expect(sanitizeDigits(undefined, 3)).toBe('')
    })
})
