import { describe, expect, it } from 'vitest'

import { tooltipQualityVar } from '@/utils/quality'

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
