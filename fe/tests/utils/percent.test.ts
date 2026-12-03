import { describe, expect, it } from 'vitest'

import { bpsAsPercent, formatTenths } from '@/utils/percent'

describe('formatTenths', () => {
    it.each([
        [0, '0.0'],
        [5, '0.5'],
        [250, '25.0'],
        [1000, '100.0'],
        [333, '33.3'],
    ])('%i reads %s', (tenths, text) => {
        expect(formatTenths(tenths)).toBe(text)
    })
})

describe('bpsAsPercent', () => {
    it.each([
        [0, '0'],
        [500, '5'],
        [1500, '15'],
        [2105, '21.1'],
        [2104, '21'],
        [2130, '21.3'],
        [5, '0.1'],
        [10000, '100'],
        [30000, '300'],
    ])('%i basis points read %s', (bps, text) => {
        expect(bpsAsPercent(bps)).toBe(text)
    })
})
