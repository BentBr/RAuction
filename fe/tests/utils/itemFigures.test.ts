import { describe, expect, it } from 'vitest'

import {
    cheapestFactions,
    cheapestOfPrices,
    isEmphasised,
    listingFactionCount,
    totalQuantity,
    totalSoldPerDay,
} from '@/utils/itemFigures'

import { rulesetItem } from '../helpers/fixtures'

describe('item figures', () => {
    it('names the cheapest faction', () => {
        expect(cheapestFactions(rulesetItem(1, { alliance: 500, horde: 300, neutral: 900 }))).toEqual(['horde'])
    })

    it('names every faction on a tie and none when nobody lists the item', () => {
        expect(cheapestFactions(rulesetItem(1, { alliance: 300, horde: 300 }))).toEqual(['alliance', 'horde'])
        expect(cheapestFactions(rulesetItem(1))).toEqual([])
    })

    it('emphasises the cheapest only when two factions list the item', () => {
        const both = rulesetItem(1, { alliance: 500, horde: 300 })
        expect(isEmphasised(both, 'horde')).toBe(true)
        expect(isEmphasised(both, 'alliance')).toBe(false)
        const alone = rulesetItem(2, { horde: 300 })
        expect(listingFactionCount(alone)).toBe(1)
        expect(isEmphasised(alone, 'horde')).toBe(false)
    })

    it('sums units and estimated sales over the factions', () => {
        const item = rulesetItem(1, { alliance: 500, horde: 300 })
        expect(totalQuantity(item)).toBe(24)
        expect(totalSoldPerDay(item)).toBe(6)
    })
})

describe('item figures over a subset of the factions', () => {
    const item = rulesetItem(1, { alliance: 500, horde: 300, neutral: 900 })

    it('sums only the selected factions', () => {
        expect(totalQuantity(item, ['horde', 'neutral'])).toBe(24)
        expect(totalSoldPerDay(item, ['horde'])).toBe(3)
    })

    it('emphasises the cheapest only when two selected factions list the item', () => {
        expect(isEmphasised(item, 'horde', ['horde', 'neutral'])).toBe(true)
        expect(isEmphasised(item, 'horde', ['horde'])).toBe(false)
        expect(listingFactionCount(item, ['alliance'])).toBe(1)
    })

    it('names the cheapest of the selected factions', () => {
        expect(cheapestFactions({ ...item, lowest_price: 500 }, ['alliance', 'neutral'])).toEqual(['alliance'])
    })
})

describe('cheapestOfPrices', () => {
    it('names the lowest price, several on a tie, skipping unlisted factions', () => {
        expect(cheapestOfPrices({ alliance: 500, horde: null, neutral: 300 })).toEqual(['neutral'])
        expect(cheapestOfPrices({ alliance: 300, horde: 300, neutral: 900 })).toEqual(['alliance', 'horde'])
        expect(cheapestOfPrices({ alliance: null, horde: null, neutral: null })).toEqual([])
    })
})
