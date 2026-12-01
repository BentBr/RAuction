import { describe, expect, it } from 'vitest'

import { keepPreviousWhileSame, selectionKey } from '@/api/keepPrevious'

function previousQuery(selection: unknown): { queryKey: readonly unknown[] } {
    return { queryKey: ['scans', selection, 1] }
}

describe('keepPreviousWhileSame', () => {
    it('keeps the previous data while the selection is unchanged (paging)', () => {
        const keep = keepPreviousWhileSame<string[]>(2)
        expect(keep(['old'], previousQuery(2))).toEqual(['old'])
    })

    it('drops the previous data when the selection changed', () => {
        const keep = keepPreviousWhileSame<string[]>(3)
        expect(keep(['old'], previousQuery(2))).toBeUndefined()
    })

    it('has nothing to keep without a previous query', () => {
        const keep = keepPreviousWhileSame<string[]>(2)
        expect(keep(undefined, undefined)).toBeUndefined()
    })
})

describe('selectionKey', () => {
    it('is equal for equal parts and differs when any part differs', () => {
        expect(selectionKey('pvp', { a: 1 })).toBe(selectionKey('pvp', { a: 1 }))
        expect(selectionKey('pvp', { a: 1 })).not.toBe(selectionKey('pvp', { a: 2 }))
        expect(selectionKey(null)).not.toBe(selectionKey('null'))
    })
})
