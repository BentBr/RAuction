import { readFileSync } from 'node:fs'

import { describe, expect, it } from 'vitest'

import { vuetifyTheme } from '@/design-system/theme'

describe('design tokens', () => {
    it('uses the theme background as the browser theme colour', () => {
        const html = readFileSync('index.html', 'utf8')
        const match = /<meta name="theme-color" content="([^"]+)"/.exec(html)
        expect(match?.[1]).toBe(vuetifyTheme.themes.dark.colors?.['background'])
    })
})
