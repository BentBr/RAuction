import { describe, expect, it } from 'vitest'

import {
    dealSettingsToApi,
    discountTenths,
    EMPTY_DEAL_SETTINGS,
    formatTenths,
    hasDealSettings,
    parseDealSettings,
    percentToBps,
    validateDealSettings,
    type DealSettings,
} from '@/utils/dealSettings'

const settings = (patch: Partial<DealSettings>): DealSettings => ({ ...EMPTY_DEAL_SETTINGS, ...patch })

describe('percentToBps', () => {
    it.each([
        [0, 0],
        [25, 2500],
        [100, 10000],
    ])('%i percent is %i basis points', (percent, bps) => {
        expect(percentToBps(percent)).toBe(bps)
    })

    it.each([12.5, Number.NaN, Number.POSITIVE_INFINITY])('is null for %s, which is not a whole percent', (percent) => {
        expect(percentToBps(percent)).toBeNull()
    })
})

describe('parseDealSettings and hasDealSettings', () => {
    it('reads the keys as typed and ignores arrays beyond the first value', () => {
        expect(
            parseDealSettings({ min_discount: ' 30 ', min_sold: ['5', '6'], max_share: undefined, window_days: null }),
        ).toEqual(settings({ minDiscount: '30', minSold: '5' }))
    })

    it('keeps a long value as it is and reports it as out of range instead of cutting it', () => {
        const parsed = parseDealSettings({ min_sold: '123456789012' })
        expect(parsed.minSold).toBe('123456789012')
        expect(validateDealSettings(parsed)).toEqual({ minSold: 'range' })
        expect(dealSettingsToApi(parsed)).toEqual({})
    })

    it('tells whether anything is set', () => {
        expect(hasDealSettings(EMPTY_DEAL_SETTINGS)).toBe(false)
        expect(hasDealSettings(settings({ minSold: '0' }))).toBe(true)
    })
})

describe('validateDealSettings', () => {
    it('accepts unset fields and the ends of every range', () => {
        expect(validateDealSettings(EMPTY_DEAL_SETTINGS)).toEqual({})
        expect(
            validateDealSettings(
                settings({ minDiscount: '0', minSold: '1000000', maxShare: '100', windowDays: '30', minDays: '30' }),
            ),
        ).toEqual({})
    })

    it.each([
        ['minDiscount', '101'],
        ['minDiscount', 'abc'],
        ['minDiscount', '-1'],
        ['minDiscount', '1.5'],
        ['minSold', '1000001'],
        ['maxShare', '101'],
        ['windowDays', '0'],
        ['windowDays', '31'],
        ['minDays', '0'],
        ['minDays', '31'],
    ] as const)('rejects %s = %s as out of range', (field, value) => {
        expect(validateDealSettings(settings({ [field]: value }))).toEqual({ [field]: 'range' })
    })

    it('rejects a minimum of days above the look-back', () => {
        expect(validateDealSettings(settings({ windowDays: '3', minDays: '4' }))).toEqual({ minDays: 'order' })
        expect(validateDealSettings(settings({ windowDays: '4', minDays: '4' }))).toEqual({})
    })

    it('reports the range error rather than the order error for a bad minimum', () => {
        expect(validateDealSettings(settings({ windowDays: '3', minDays: '99' }))).toEqual({ minDays: 'range' })
    })
})

describe('dealSettingsToApi', () => {
    it('sends percent as basis points and the rest as typed', () => {
        expect(
            dealSettingsToApi(
                settings({ minDiscount: '30', minSold: '5', maxShare: '20', windowDays: '7', minDays: '3' }),
            ),
        ).toEqual({
            min_discount_bps: 3000,
            min_sold_per_day: 5,
            max_share_bps: 2000,
            window_days: 7,
            min_days: 3,
        })
    })

    it('leaves unset and invalid fields out, and keeps a zero', () => {
        expect(dealSettingsToApi(settings({ minDiscount: '0', minSold: 'x' }))).toEqual({ min_discount_bps: 0 })
    })
})

describe('discountTenths', () => {
    it('is the saving against the reference in tenths of a percent, rounded half up', () => {
        expect(discountTenths(75, 100)).toBe(250)
        expect(discountTenths(2, 3)).toBe(333)
        expect(discountTenths(1, 3)).toBe(667)
        expect(discountTenths(199, 200)).toBe(5)
        expect(discountTenths(0, 100)).toBe(1000)
    })

    it('is zero at or above the reference and null without one', () => {
        expect(discountTenths(100, 100)).toBe(0)
        expect(discountTenths(150, 100)).toBe(0)
        expect(discountTenths(10, 0)).toBeNull()
        expect(discountTenths(10, Number.NaN)).toBeNull()
    })
})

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
