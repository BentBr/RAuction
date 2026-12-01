import { describe, expect, it } from 'vitest'

import { parseIntParam } from '@/utils/query'

describe('parseIntParam', () => {
    it('parses a positive integer', () => {
        expect(parseIntParam('3', 1)).toBe(3)
    })

    it('takes the first of repeated values', () => {
        expect(parseIntParam(['4', '5'], 1)).toBe(4)
    })

    it.each([undefined, null, '', 'abc', '-2', '1.5', '0', '1e3', ' 3', '9999999999'])('falls back for %s', (value) => {
        expect(parseIntParam(value, 7)).toBe(7)
    })

    it('enforces the range', () => {
        expect(parseIntParam('5', 1, { max: 4 })).toBe(1)
        expect(parseIntParam('2', 9, { min: 3 })).toBe(9)
        expect(parseIntParam('0', 9, { min: 0 })).toBe(0)
    })

    it('enforces the allowed values', () => {
        expect(parseIntParam('25', 50, { allowed: [10, 25, 50] })).toBe(25)
        expect(parseIntParam('26', 50, { allowed: [10, 25, 50] })).toBe(50)
    })
})
