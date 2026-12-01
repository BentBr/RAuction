import { describe, expect, it } from 'vitest'

import { FACTIONS, parseFaction } from '@/utils/faction'
import { hasListings, totalListings } from '@/api/rulesetListings'

import { ruleset, rulesetMarket } from '../helpers/fixtures'

describe('parseFaction', () => {
    it.each(FACTIONS)('accepts %s', (faction) => {
        expect(parseFaction(faction)).toBe(faction)
        expect(parseFaction([faction, 'horde'])).toBe(faction)
    })

    it.each([null, undefined, '', 'Horde', 'orcs'])('reads %s as no faction', (value) => {
        expect(parseFaction(value)).toBeNull()
    })
})

describe('ruleset helpers', () => {
    it('sums items and commodities over every house', () => {
        expect(totalListings(ruleset('pvp'))).toBe(3 * 1500)
    })

    it('has listings when any house is not empty', () => {
        const markets = [rulesetMarket('alliance', { empty: true }), rulesetMarket('horde')]
        expect(hasListings(ruleset('pvp', { markets }))).toBe(true)
    })

    it('has no listings when every house is empty or none is stored', () => {
        expect(hasListings(ruleset('a', { markets: [rulesetMarket('alliance', { empty: true })] }))).toBe(false)
        expect(hasListings(ruleset('b', { markets: [] }))).toBe(false)
        expect(totalListings(ruleset('b', { markets: [] }))).toBe(0)
    })
})
