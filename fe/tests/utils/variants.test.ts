import { describe, expect, it } from 'vitest'

import { mergeVariants, resolveVariant } from '@/utils/variants'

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

describe('resolveVariant', () => {
    it('keeps a variant the item has', () => {
        expect(resolveVariant('b:1', ['', 'b:1'])).toBe('b:1')
    })

    it('falls back to the first variant, the cheapest, and to the plain item without variants', () => {
        expect(resolveVariant('gone', ['b:1', ''])).toBe('b:1')
        expect(resolveVariant(null, ['', 'b:1'])).toBe('')
        expect(resolveVariant(null, [])).toBe('')
    })

    it('accepts the plain item when it is asked for', () => {
        expect(resolveVariant('', ['', 'b:1'])).toBe('')
    })
})
