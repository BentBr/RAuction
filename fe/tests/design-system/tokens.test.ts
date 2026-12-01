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

type Rgb = [number, number, number]

function rgb(hex: string): Rgb {
    const value = Number.parseInt(hex.slice(1), 16)
    return [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}

function luminance(hex: string): number {
    const [r, g, b] = rgb(hex).map((channel) => {
        const unit = channel / 255
        return unit <= 0.03928 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4
    })
    return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0)
}

function contrast(foreground: string, background: string): number {
    const [light, dark] = [luminance(foreground), luminance(background)].sort((a, b) => b - a)
    return ((light ?? 0) + 0.05) / ((dark ?? 0) + 0.05)
}

describe('faction tokens', () => {
    const themes = Object.entries(vuetifyTheme.themes)

    it.each(themes)('are readable on the %s surface', (_name, theme) => {
        const colors: Record<string, string> = {}
        for (const [key, value] of Object.entries(theme.colors ?? {})) {
            if (typeof value === 'string') colors[key] = value
        }
        for (const faction of ['alliance', 'horde', 'neutral']) {
            const colour = colors[`faction-${faction}`]
            expect(colour, faction).toBeDefined()
            expect(contrast(colour ?? '', colors['surface'] ?? ''), faction).toBeGreaterThanOrEqual(4.5)
        }
    })

    it('defines the same tokens in both themes', () => {
        const [dark, light] = themes.map(([, theme]) => Object.keys(theme.colors ?? {}).sort())
        expect(light).toEqual(dark)
    })
})
