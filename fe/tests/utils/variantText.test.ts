import { describe, expect, it } from 'vitest'

import { createAppI18n } from '@/i18n'
import { matchesVariant, sortVariantOptions, variantLabels, variantText } from '@/utils/variants'

const i18n = createAppI18n().global
const text = (key: string, label: Parameters<typeof variantText>[1]) =>
    variantText(key, label, { t: (k, named) => (named ? i18n.t(k, named) : i18n.t(k)), has: (k) => i18n.te(k) })

describe('variantText', () => {
    it('calls the plain item Standard, whatever the label', () => {
        expect(text('', null)).toBe('Standard')
        expect(text('', { name: 'of the Monkey', stats: [] })).toBe('Standard')
    })

    it('shows the name and the stats in parentheses', () => {
        const label = { name: 'of the Monkey', stats: ['agility', 'stamina'] }
        expect(text('b:1', label)).toBe('of the Monkey (Agility, Stamina)')
    })

    it('leaves out the parentheses for a name without stats', () => {
        expect(text('b:1', { name: 'of the Whale', stats: ['spirit'] })).toBe('of the Whale (Spirit)')
        expect(text('b:1', { name: 'of the Whale', stats: [] })).toBe('of the Whale')
    })

    it('shows the stats for a label without a name', () => {
        expect(text('b:1', { name: null, stats: ['agility', 'stamina'] })).toBe('Agility, Stamina')
        expect(text('b:1', { name: null, stats: ['spirit'] })).toBe('Spirit')
    })

    it('shows the raw key when nothing is known', () => {
        expect(text('b:99', null)).toBe('b:99')
        expect(text('b:99', { name: null, stats: [] })).toBe('b:99')
    })

    it('labels the other known stats and shows an unknown one capitalised with spaces', () => {
        const label = { name: 'of Protection', stats: ['arcane_resistance', 'spell_power', 'holy_aura'] }
        expect(text('b:1', label)).toBe('of Protection (Arcane resistance, Spell power, Holy aura)')
    })
})

describe('variantLabels', () => {
    it('keeps the first label found for each key', () => {
        const label = { name: 'of Fire', stats: [] }
        const map = variantLabels([
            [{ variant: 'b:1', variant_label: null }],
            [
                { variant: 'b:1', variant_label: label },
                { variant: '', variant_label: null },
            ],
        ])
        expect(map.get('b:1')).toEqual(label)
        expect(map.get('')).toBeNull()
    })
})

describe('sortVariantOptions', () => {
    it('puts the plain item first, then names, then bare keys', () => {
        const labels = new Map([
            ['a', { name: 'of the Whale', stats: [] }],
            ['b', { name: 'of the Bear', stats: [] }],
            ['c', { name: 'of the Bear', stats: [] }],
            ['d', { name: null, stats: [] }],
            ['e', null],
            ['', null],
        ])
        expect(sortVariantOptions(['e', 'd', 'a', 'b', 'c', ''], labels)).toEqual(['', 'b', 'c', 'a', 'd', 'e'])
    })
})

describe('matchesVariant', () => {
    const title = 'of the Monkey (Agility, Stamina)'

    it('matches by name or stat, ignoring case', () => {
        expect(matchesVariant(title, 'monkey')).toBe(true)
        expect(matchesVariant(title, 'STAMINA')).toBe(true)
    })

    it('needs every word and ignores surrounding spaces', () => {
        expect(matchesVariant(title, ' monkey  stamina ')).toBe(true)
        expect(matchesVariant(title, 'monkey spirit')).toBe(false)
        expect(matchesVariant(title, 'whale')).toBe(false)
    })

    it('matches everything for an empty query', () => {
        expect(matchesVariant(title, '')).toBe(true)
        expect(matchesVariant(title, '   ')).toBe(true)
    })
})
