import { describe, expect, it } from 'vitest'

import { formatMoney, moneyParts, moneyText, toCopper } from '@/utils/money'

describe('formatMoney', () => {
    it('splits copper into gold, silver and copper', () => {
        expect(formatMoney(123456)).toEqual({ gold: 12, silver: 34, copper: 56 })
    })

    it('keeps small amounts as copper only', () => {
        expect(formatMoney(99)).toEqual({ gold: 0, silver: 0, copper: 99 })
    })

    it('splits the magnitude of a negative amount', () => {
        expect(formatMoney(-150)).toEqual({ gold: 0, silver: 1, copper: 50 })
    })
})

describe('toCopper', () => {
    it('is the inverse of formatMoney', () => {
        expect(toCopper({ gold: 12, silver: 34, copper: 56 })).toBe(123456)
        expect(toCopper(formatMoney(987654321))).toBe(987654321)
    })

    it('carries units over the 99 mark', () => {
        expect(toCopper({ gold: 0, silver: 150, copper: 0 })).toBe(15000)
    })
})

describe('moneyParts and moneyText', () => {
    const suffix = { gold: 'g', silver: 's', copper: 'c' }

    it.each([
        [123456, '12g 34s 56c'],
        [5000, '50s 0c'],
        [0, '0c'],
        [-150, '-1s 50c'],
        [Number.NaN, ''],
    ])('reads %i as "%s"', (copper, expected) => {
        expect(moneyText(copper, suffix)).toBe(expected)
    })

    it('names the unit of every part', () => {
        expect(moneyParts(10100, suffix).map((part) => part.unit)).toEqual(['gold', 'silver', 'copper'])
    })
})
