import { describe, expect, it } from 'vitest'

import { toDealQuery } from '@/api/dealQuery'
import { EMPTY_DEAL_SETTINGS, type DealSettings } from '@/utils/dealSettings'

const none = { faction: null, classId: null, subclassId: null }
const settings = (patch: Partial<DealSettings>): DealSettings => ({ ...EMPTY_DEAL_SETTINGS, ...patch })

describe('toDealQuery', () => {
    it('sends only the paging when nothing is chosen', () => {
        expect(toDealQuery(none, EMPTY_DEAL_SETTINGS, 1, 50)).toEqual({ page: 1, size: 50 })
    })

    it('sends the faction, the category and every set setting', () => {
        const query = toDealQuery(
            { faction: 'horde', classId: 2, subclassId: 7 },
            settings({ minDiscount: '30', maxSold: '80', priceMin: '100', priceMax: '900', maxCost: '5000' }),
            2,
            25,
        )
        expect(query).toEqual({
            faction: 'horde',
            class: 2,
            subclass: 7,
            min_discount_bps: 3000,
            max_sold_per_day: 80,
            price_min: 100,
            price_max: 900,
            max_cost: 5000,
            page: 2,
            size: 25,
        })
    })

    it('sends a class on its own, and never a subclass without a class', () => {
        expect(toDealQuery({ ...none, classId: 0 }, EMPTY_DEAL_SETTINGS, 1, 50)).toEqual({
            class: 0,
            page: 1,
            size: 50,
        })
        expect(toDealQuery({ ...none, subclassId: 7 }, EMPTY_DEAL_SETTINGS, 1, 50)).toEqual({ page: 1, size: 50 })
    })

    it('sends nothing while a setting is invalid', () => {
        expect(toDealQuery(none, settings({ priceMin: '5', priceMax: '4' }), 1, 50)).toBeNull()
        expect(toDealQuery(none, settings({ maxCost: '0' }), 1, 50)).toBeNull()
    })

    it('compares a maximum sold with the server default minimum when it is known', () => {
        const defaults = {
            min_discount_bps: 2500,
            min_sold_per_day: 20,
            max_share_bps: 2000,
            window_days: 14,
            min_days: 5,
        }
        expect(toDealQuery(none, settings({ maxSold: '10' }), 1, 50, defaults)).toBeNull()
        expect(toDealQuery(none, settings({ maxSold: '10' }), 1, 50)).toEqual({
            max_sold_per_day: 10,
            page: 1,
            size: 50,
        })
    })
})
