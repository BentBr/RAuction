import { describe, expect, it } from 'vitest'

import { defaultVariant, listedVariant, mergeVariants, resolveVariant, variantPrices } from '@/utils/variants'

const v = (variant: string, min_price: number | null) => ({ variant, min_price })

describe('mergeVariants', () => {
    it('lists each variant once, cheapest first, over the factions', () => {
        const merged = mergeVariants([
            [v('', 500), v('b:1', 900)],
            [v('b:1', 300), v('b:2', 700)],
        ])
        expect(merged).toEqual(['b:1', '', 'b:2'])
    })

    it('puts a variant nobody lists last and breaks ties by name', () => {
        expect(mergeVariants([[v('b:9', null), v('b:3', 100), v('', 100)]])).toEqual(['', 'b:3', 'b:9'])
        expect(mergeVariants([[v('b:2', null), v('b:1', null)]])).toEqual(['b:1', 'b:2'])
    })

    it('is empty without variants', () => {
        expect(mergeVariants([])).toEqual([])
    })

    it('keeps the price of a variant a later faction lists after one that does not', () => {
        expect(mergeVariants([[v('b:1', null)], [v('b:1', 10), v('', 20)]])).toEqual(['b:1', ''])
    })
})

describe('defaultVariant', () => {
    it('is the plain item when any faction lists it', () => {
        expect(defaultVariant([[v('b:1', 100)], [v('', 900)]])).toBe('')
    })

    it('is the cheapest listed variant when the plain item is listed nowhere', () => {
        expect(defaultVariant([[v('', null), v('b:2', 300)], [v('b:1', 200)]])).toBe('b:1')
    })

    it('is the plain item for an item nobody lists', () => {
        expect(defaultVariant([[v('', null)], []])).toBe('')
        expect(defaultVariant([])).toBe('')
    })
})

describe('resolveVariant', () => {
    it('keeps a variant the item has, also the plain one', () => {
        expect(resolveVariant('b:1', ['', 'b:1'], '')).toBe('b:1')
        expect(resolveVariant('', ['', 'b:1'], 'b:1')).toBe('')
    })

    it('falls back for a missing or unknown variant', () => {
        expect(resolveVariant(null, ['', 'b:1'], 'b:1')).toBe('b:1')
        expect(resolveVariant('gone', ['', 'b:1'], '')).toBe('')
    })
})

describe('variantPrices', () => {
    it('gives the price of the variant per faction and null where it is not listed or missing', () => {
        const prices = variantPrices(
            {
                alliance: { variants: [v('', 900), v('b:5', 500)] },
                horde: { variants: [v('', 700)] },
                neutral: { variants: [v('b:5', null)] },
            },
            'b:5',
        )
        expect(prices).toEqual({ alliance: 500, horde: null, neutral: null })
    })
})

describe('listedVariant', () => {
    it('finds a listed variant and nothing for a missing or unlisted one', () => {
        const list = [v('', 100), v('b:5', null)]
        expect(listedVariant(list, '')).toEqual(v('', 100))
        expect(listedVariant(list, 'b:5')).toBeUndefined()
        expect(listedVariant(list, 'b:9')).toBeUndefined()
    })
})
