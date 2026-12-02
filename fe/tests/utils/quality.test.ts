import { describe, expect, it } from 'vitest'

import { createAppI18n } from '@/i18n'
import { FILTER_QUALITIES, QUALITIES, qualityVar, tooltipQualityVar } from '@/utils/quality'

describe('the quality list', () => {
    it.each(QUALITIES)('%s has a label and resolves to its own colours', (quality) => {
        const i18n = createAppI18n().global
        expect(i18n.te(`items.quality.${quality}`)).toBe(true)
        expect(i18n.t(`items.quality.${quality}`)).not.toBe('')
        expect(qualityVar(quality)).toBe(`var(--v-theme-quality-${quality.toLowerCase()})`)
        expect(tooltipQualityVar(quality)).toBe(`var(--v-theme-tooltip-quality-${quality.toLowerCase()})`)
    })

    it('offers in the filter only qualities of the one list', () => {
        expect(FILTER_QUALITIES.filter((quality) => !QUALITIES.some((known) => known === quality))).toEqual([])
        expect(FILTER_QUALITIES).toEqual(['POOR', 'COMMON', 'UNCOMMON', 'RARE', 'EPIC', 'LEGENDARY'])
    })
})

describe('tooltipQualityVar', () => {
    it('names the tooltip colour of a quality, whatever its case', () => {
        expect(tooltipQualityVar('LEGENDARY')).toBe('var(--v-theme-tooltip-quality-legendary)')
        expect(tooltipQualityVar('rare')).toBe('var(--v-theme-tooltip-quality-rare)')
    })

    it('reads an unknown or missing quality as common', () => {
        expect(tooltipQualityVar('MYTHIC')).toBe('var(--v-theme-tooltip-quality-common)')
        expect(tooltipQualityVar(null)).toBe('var(--v-theme-tooltip-quality-common)')
    })
})
