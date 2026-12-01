import { afterEach, describe, expect, it, vi } from 'vitest'

import { formatCount } from '@/utils/number'
import { qualityVar } from '@/utils/quality'
import { readStorage, writeStorage } from '@/utils/safeStorage'

describe('formatCount', () => {
    it('groups thousands', () => {
        expect(formatCount(1234567)).toBe('1,234,567')
    })
})

describe('qualityVar', () => {
    it.each([
        ['EPIC', 'var(--v-theme-quality-epic)'],
        ['Rare', 'var(--v-theme-quality-rare)'],
        ['POOR', 'var(--v-theme-quality-poor)'],
    ])('maps %s to its theme colour', (quality, expected) => {
        expect(qualityVar(quality)).toBe(expected)
    })

    it.each([null, undefined, '', 'MYTHIC'])('reads %s as common', (quality) => {
        expect(qualityVar(quality)).toBe('var(--v-theme-quality-common)')
    })
})

describe('safeStorage', () => {
    afterEach(() => {
        vi.restoreAllMocks()
    })

    it('round-trips a value', () => {
        writeStorage('k', 'v')
        expect(readStorage('k')).toBe('v')
    })

    it('reads null for a missing key', () => {
        expect(readStorage('missing')).toBeNull()
    })

    it('survives blocked storage', () => {
        vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
            throw new Error('blocked')
        })
        vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
            throw new Error('blocked')
        })
        expect(readStorage('k')).toBeNull()
        expect(() => {
            writeStorage('k', 'v')
        }).not.toThrow()
    })
})
