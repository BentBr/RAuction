import { describe, expect, it } from 'vitest'

import {
    dealSettingsToApi,
    defaultText,
    effectiveDealSettings,
    EMPTY_DEAL_SETTINGS,
    hasDealSettings,
    needsDealDefaults,
    parseDealSettings,
    validateDealSettings,
    type DealSettings,
} from '@/utils/dealSettings'

const settings = (patch: Partial<DealSettings>): DealSettings => ({ ...EMPTY_DEAL_SETTINGS, ...patch })

const DEFAULTS = {
    min_discount_bps: 2500,
    min_sold_per_day: 20,
    max_share_bps: 2050,
    window_days: 14,
    min_days: 5,
}

describe('the sold maximum, the prices and the investment', () => {
    it('reads their keys as typed', () => {
        expect(parseDealSettings({ max_sold: '80', price_min: '100', price_max: '900', max_cost: '5000' })).toEqual(
            settings({ maxSold: '80', priceMin: '100', priceMax: '900', maxCost: '5000' }),
        )
        expect(hasDealSettings(settings({ maxCost: '1' }))).toBe(true)
    })

    it('sends each as its API parameter in copper and units, not basis points', () => {
        expect(dealSettingsToApi(settings({ maxSold: '80', priceMin: '0', priceMax: '900', maxCost: '5000' }))).toEqual(
            {
                max_sold_per_day: 80,
                price_min: 0,
                price_max: 900,
                max_cost: 5000,
            },
        )
    })

    it('accepts the ends of their ranges', () => {
        expect(
            validateDealSettings(
                settings({ maxSold: '1000000', priceMin: '0', priceMax: '999999999999999', maxCost: '1' }),
            ),
        ).toEqual({})
    })

    it.each([
        [{ maxSold: '1000001' }, { maxSold: 'range' }],
        [{ maxSold: 'x' }, { maxSold: 'range' }],
        [{ priceMin: '1.5' }, { priceMin: 'range' }],
        [{ priceMax: '1000000000000000' }, { priceMax: 'range' }],
        [{ maxCost: '0' }, { maxCost: 'range' }],
        [{ maxCost: '-1' }, { maxCost: 'range' }],
    ] as const)('rejects %j', (patch, errors) => {
        expect(validateDealSettings(settings(patch))).toEqual(errors)
        expect(dealSettingsToApi(settings(patch))).toEqual({})
    })

    it('rejects a highest price below the lowest, and accepts equal prices', () => {
        expect(validateDealSettings(settings({ priceMin: '500', priceMax: '499' }))).toEqual({ priceMax: 'priceOrder' })
        expect(validateDealSettings(settings({ priceMin: '500', priceMax: '500' }))).toEqual({})
        expect(validateDealSettings(settings({ priceMax: '5' }))).toEqual({})
    })

    it('rejects a maximum sold below the typed minimum, and accepts an equal one', () => {
        expect(validateDealSettings(settings({ minSold: '30', maxSold: '29' }))).toEqual({ maxSold: 'belowMinSold' })
        expect(validateDealSettings(settings({ minSold: '30', maxSold: '30' }))).toEqual({})
    })

    it('judges a maximum sold without a minimum against the server default once known', () => {
        expect(validateDealSettings(settings({ maxSold: '19' }), DEFAULTS)).toEqual({ maxSold: 'belowMinSold' })
        expect(validateDealSettings(settings({ maxSold: '20' }), DEFAULTS)).toEqual({})
        expect(validateDealSettings(settings({ maxSold: '19' }))).toEqual({})
        expect(validateDealSettings(settings({ minSold: '5', maxSold: '19' }), DEFAULTS)).toEqual({})
    })

    it('waits for the defaults only for a maximum sold without a minimum', () => {
        expect(needsDealDefaults(settings({ maxSold: '30' }))).toBe(true)
        expect(needsDealDefaults(settings({ maxSold: '30', minSold: '5' }))).toBe(false)
        expect(needsDealDefaults(settings({ priceMax: '30' }))).toBe(false)
    })

    it('lists them in the summary only once set, with no default to show', () => {
        expect(effectiveDealSettings(EMPTY_DEAL_SETTINGS, DEFAULTS).map(({ field }) => field)).toEqual([
            'minDiscount',
            'minSold',
            'maxShare',
            'windowDays',
            'minDays',
        ])
        expect(effectiveDealSettings(settings({ maxSold: '80', priceMax: '900', maxCost: '5000' }), null)).toEqual([
            { field: 'maxSold', value: '80', set: true },
            { field: 'priceMax', value: '900', set: true },
            { field: 'maxCost', value: '5000', set: true },
        ])
    })

    it('has no default text for them', () => {
        expect(defaultText('maxSold', DEFAULTS)).toBe('')
        expect(defaultText('maxCost', DEFAULTS)).toBe('')
    })
})
