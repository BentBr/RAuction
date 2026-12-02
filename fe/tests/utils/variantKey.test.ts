import { describe, expect, it } from 'vitest'

import { normalizeVariantKey } from '@/utils/variantKey'

describe('normalizeVariantKey', () => {
    it('keeps a key that has only bonus ids', () => {
        expect(normalizeVariantKey('b:5,12742')).toBe('b:5,12742')
        expect(normalizeVariantKey('')).toBe('')
    })

    it('strips the modifier part of an old key', () => {
        expect(normalizeVariantKey('b:12719;m:28=5249')).toBe('b:12719')
        expect(normalizeVariantKey('m:28=5249;b:12719')).toBe('b:12719')
    })

    it('reads a key of modifiers only as the plain item', () => {
        expect(normalizeVariantKey('m:28=7566')).toBe('')
        expect(normalizeVariantKey('m:28=1;m:29=2')).toBe('')
    })

    it('keeps text it does not know', () => {
        expect(normalizeVariantKey('junk')).toBe('junk')
    })
})
