import { describe, expect, it } from 'vitest'

import { formatMoney } from '@/utils/money'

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
