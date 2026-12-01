import { describe, expect, it } from 'vitest'

import { formatAge, formatMicrosAsMs, formatWholeMs, NO_VALUE } from '@/utils/duration'

describe('formatMicrosAsMs', () => {
    it.each([
        [0, '0.0 ms'],
        [1, '0.0 ms'],
        [49, '0.0 ms'],
        [50, '0.1 ms'],
        [999, '1.0 ms'],
        [1234, '1.2 ms'],
        [2500, '2.5 ms'],
        [1_234_567, '1,234.6 ms'],
        [-5, '0.0 ms'],
    ])('%i us reads %s', (us, expected) => {
        expect(formatMicrosAsMs(us)).toBe(expected)
    })
})

describe('formatAge', () => {
    it.each([
        [0, '0 s'],
        [42, '42 s'],
        [59, '59 s'],
        [60, '1 min'],
        [300, '5 min'],
        [3599, '59 min'],
        [3600, '1 h'],
        [10_800, '3 h'],
        [86_400, '1 d'],
        [200_000, '2 d'],
        [-3, '0 s'],
        [42.9, '42 s'],
    ])('%f seconds read %s', (seconds, expected) => {
        expect(formatAge(seconds)).toBe(expected)
    })
})

describe('values that are not numbers', () => {
    it.each([Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, undefined as unknown as number])(
        '%s shows as a dash',
        (value) => {
            expect(formatMicrosAsMs(value)).toBe(NO_VALUE)
            expect(formatAge(value)).toBe(NO_VALUE)
            expect(formatWholeMs(value)).toBe(NO_VALUE)
        },
    )

    it('shows a missing network time as a dash and rounds a real one', () => {
        expect(formatWholeMs(null)).toBe(NO_VALUE)
        expect(formatWholeMs(12.4)).toBe('12 ms')
        expect(formatWholeMs(1234.6)).toBe('1,235 ms')
    })
})
