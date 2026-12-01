import { describe, expect, it } from 'vitest'

import { toApiQuery } from '@/api/rulesetItemQuery'
import {
    DEFAULT_FILTERS,
    filtersToQuery,
    hasActiveFilters,
    levelRangeInvalid,
    normalizeSearch,
    parseItemFilters,
    priceRangeInvalid,
} from '@/utils/itemFilters'

describe('parseItemFilters', () => {
    it('gives the defaults for an empty query', () => {
        expect(parseItemFilters({})).toEqual(DEFAULT_FILTERS)
    })

    it('reads every filter', () => {
        const filters = parseItemFilters({
            search: ' sword ',
            class: '2',
            subclass: '7',
            quality: 'EPIC',
            level_min: '10',
            level_max: '60',
            price_min: '100',
            price_max: '123456789012',
            listed_only: 'false',
            sort: 'price_horde',
            desc: 'true',
        })
        expect(filters).toEqual({
            search: 'sword',
            classId: 2,
            subclassId: 7,
            quality: 'EPIC',
            levelMin: 10,
            levelMax: 60,
            priceMin: 100,
            priceMax: 123456789012,
            listedOnly: false,
            sort: 'price_horde',
            desc: true,
            factions: ['alliance', 'horde', 'neutral'],
        })
    })

    it('drops junk values instead of sending them', () => {
        const filters = parseItemFilters({
            class: 'x',
            subclass: '3',
            quality: 'MYTHIC',
            level_min: '101',
            level_max: '-1',
            price_min: '1.5',
            listed_only: 'maybe',
            sort: 'drop table',
            desc: 'true',
        })
        expect(filters).toEqual(DEFAULT_FILTERS)
    })

    it('ignores a subclass without a class, accepts class zero', () => {
        expect(parseItemFilters({ subclass: '3' }).subclassId).toBeNull()
        expect(parseItemFilters({ class: '0', subclass: '0' })).toMatchObject({ classId: 0, subclassId: 0 })
    })

    it('cuts the search to 100 characters and ignores a repeated key', () => {
        expect(parseItemFilters({ search: 'a'.repeat(150) }).search).toHaveLength(100)
        expect(parseItemFilters({ search: ['a', 'b'] }).search).toBe('a')
    })
})

describe('filtersToQuery', () => {
    it('leaves out defaults', () => {
        expect(filtersToQuery(DEFAULT_FILTERS)).toEqual({})
    })

    it('round trips through parseItemFilters', () => {
        const filters = parseItemFilters({
            search: 'ring',
            class: '4',
            subclass: '0',
            quality: 'RARE',
            level_min: '0',
            level_max: '20',
            price_min: '5',
            price_max: '9',
            listed_only: 'false',
            sort: 'spread',
            desc: 'true',
        })
        expect(parseItemFilters(filtersToQuery(filters))).toEqual(filters)
    })

    it('does not carry desc or a subclass without their owner', () => {
        expect(filtersToQuery({ ...DEFAULT_FILTERS, desc: true, subclassId: 4 })).toEqual({})
    })
})

describe('filter state', () => {
    it('reports an active filter but not a sort order', () => {
        expect(hasActiveFilters(DEFAULT_FILTERS)).toBe(false)
        expect(hasActiveFilters({ ...DEFAULT_FILTERS, sort: 'price', desc: true })).toBe(false)
        expect(hasActiveFilters({ ...DEFAULT_FILTERS, listedOnly: false })).toBe(true)
        expect(hasActiveFilters({ ...DEFAULT_FILTERS, search: 'a' })).toBe(true)
        expect(hasActiveFilters({ ...DEFAULT_FILTERS, levelMax: 0 })).toBe(true)
    })

    it('detects a minimum level above the maximum', () => {
        expect(levelRangeInvalid({ ...DEFAULT_FILTERS, levelMin: 50, levelMax: 40 })).toBe(true)
        expect(levelRangeInvalid({ ...DEFAULT_FILTERS, levelMin: 40, levelMax: 40 })).toBe(false)
        expect(levelRangeInvalid({ ...DEFAULT_FILTERS, levelMin: 50 })).toBe(false)
    })

    it('trims the search text', () => {
        expect(normalizeSearch('  a b  ')).toBe('a b')
        expect(normalizeSearch(`${'a'.repeat(99)} b`)).toBe('a'.repeat(99))
    })
})

describe('toApiQuery', () => {
    it('sends only what is set, with the paging', () => {
        expect(toApiQuery(DEFAULT_FILTERS, 1, 50)).toEqual({ listed_only: true, page: 1, size: 50 })
        expect(
            toApiQuery(
                {
                    ...DEFAULT_FILTERS,
                    search: 'x',
                    classId: 2,
                    subclassId: 1,
                    quality: 'RARE',
                    priceMax: 10,
                    sort: 'price',
                    desc: true,
                },
                3,
                25,
            ),
        ).toEqual({
            search: 'x',
            class: 2,
            subclass: 1,
            quality: 'RARE',
            price_max: 10,
            listed_only: true,
            sort: 'price',
            desc: true,
            page: 3,
            size: 25,
        })
    })

    it('sends the level and minimum price bounds', () => {
        expect(toApiQuery({ ...DEFAULT_FILTERS, levelMin: 1, levelMax: 2, priceMin: 3 }, 1, 50)).toMatchObject({
            level_min: 1,
            level_max: 2,
            price_min: 3,
        })
    })

    it('sends nothing when the level range contradicts itself', () => {
        expect(toApiQuery({ ...DEFAULT_FILTERS, levelMin: 9, levelMax: 1 }, 1, 50)).toBeNull()
    })
})

describe('price range and repeated keys', () => {
    it('detects a minimum price above the maximum price', () => {
        expect(priceRangeInvalid({ ...DEFAULT_FILTERS, priceMin: 500, priceMax: 100 })).toBe(true)
        expect(priceRangeInvalid({ ...DEFAULT_FILTERS, priceMin: 100, priceMax: 100 })).toBe(false)
        expect(priceRangeInvalid({ ...DEFAULT_FILTERS, priceMin: 500 })).toBe(false)
    })

    it('sends nothing when the price range contradicts itself', () => {
        expect(toApiQuery({ ...DEFAULT_FILTERS, priceMin: 9, priceMax: 1 }, 1, 50)).toBeNull()
    })

    it('takes the first value of a repeated search key', () => {
        expect(parseItemFilters({ search: ['sword', 'axe'] }).search).toBe('sword')
    })
})

describe('faction selection', () => {
    it('selects all three by default and leaves the key out', () => {
        expect(parseItemFilters({}).factions).toEqual(['alliance', 'horde', 'neutral'])
        expect(filtersToQuery(DEFAULT_FILTERS)).not.toHaveProperty('factions')
        expect(filtersToQuery({ ...DEFAULT_FILTERS, factions: ['alliance', 'horde', 'neutral'] })).toEqual({})
    })

    it('reads a subset, drops invalid names and normalises the order', () => {
        expect(parseItemFilters({ factions: 'neutral,horde' }).factions).toEqual(['horde', 'neutral'])
        expect(parseItemFilters({ factions: 'horde,bogus,horde' }).factions).toEqual(['horde'])
        expect(parseItemFilters({ factions: ['neutral', 'alliance'] }).factions).toEqual(['neutral'])
    })

    it('falls back to all three when no valid name is left', () => {
        expect(parseItemFilters({ factions: 'bogus' }).factions).toEqual(['alliance', 'horde', 'neutral'])
        expect(parseItemFilters({ factions: '' }).factions).toEqual(['alliance', 'horde', 'neutral'])
    })

    it('writes a subset normalised and round trips', () => {
        const filters = parseItemFilters({ factions: 'neutral,horde' })
        expect(filtersToQuery(filters)).toEqual({ factions: 'horde,neutral' })
        expect(parseItemFilters(filtersToQuery(filters))).toEqual(filters)
    })

    it('counts a subset as an active filter', () => {
        expect(hasActiveFilters({ ...DEFAULT_FILTERS, factions: ['horde'] })).toBe(true)
    })

    it('falls back to the default sort for the price of a faction that is not selected', () => {
        expect(parseItemFilters({ factions: 'horde', sort: 'price_alliance', desc: 'true' })).toMatchObject({
            sort: null,
            desc: false,
        })
        expect(parseItemFilters({ factions: 'horde', sort: 'price_horde' }).sort).toBe('price_horde')
        expect(parseItemFilters({ factions: 'horde,neutral', sort: 'spread' }).sort).toBe('spread')
    })

    it('sends the subset to the API only when it is not all three', () => {
        expect(toApiQuery(DEFAULT_FILTERS, 1, 50)).not.toHaveProperty('factions')
        expect(toApiQuery({ ...DEFAULT_FILTERS, factions: ['horde', 'neutral'] }, 1, 50)).toMatchObject({
            factions: 'horde,neutral',
        })
    })

    it('drops the spread sort when one house is selected', () => {
        expect(parseItemFilters({ factions: 'horde', sort: 'spread', desc: 'true' })).toMatchObject({
            sort: null,
            desc: false,
        })
        expect(parseItemFilters({ factions: 'horde,neutral', sort: 'spread' }).sort).toBe('spread')
    })

    it('does not write a sort the selection cannot apply', () => {
        const query = filtersToQuery({ ...DEFAULT_FILTERS, factions: ['horde'], sort: 'price_alliance', desc: true })
        expect(query).toEqual({ factions: 'horde' })
        expect(filtersToQuery({ ...DEFAULT_FILTERS, factions: ['horde'], sort: 'spread' })).toEqual({
            factions: 'horde',
        })
    })
})
