import { readFileSync } from 'node:fs'

import { describe, expect, it } from 'vitest'

import { vuetifyTheme } from '@/design-system/theme'
import { QUALITIES } from '@/utils/quality'

type Rgb = [number, number, number]
type Colors = Record<string, string>

function rgb(hex: string): Rgb {
    const value = Number.parseInt(hex.slice(1), 16)
    return [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}

function hex(channels: Rgb): string {
    return `#${channels.map((channel) => Math.round(channel).toString(16).padStart(2, '0')).join('')}`
}

function luminance(colour: string): number {
    const [r, g, b] = rgb(colour).map((channel) => {
        const unit = channel / 255
        return unit <= 0.03928 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4
    })
    return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0)
}

function contrast(foreground: string, background: string): number {
    const [light, dark] = [luminance(foreground), luminance(background)].sort((a, b) => b - a)
    return ((light ?? 0) + 0.05) / ((dark ?? 0) + 0.05)
}

/** `colour` laid over `background` at `alpha`: what a tonal chip paints behind its text. */
function blend(colour: string, background: string, alpha: number): string {
    const top = rgb(colour)
    const bottom = rgb(background)
    return hex([0, 1, 2].map((i) => (top[i] ?? 0) * alpha + (bottom[i] ?? 0) * (1 - alpha)) as Rgb)
}

function stringColors(colors: Record<string, unknown> | undefined): Colors {
    const result: Colors = {}
    for (const [key, value] of Object.entries(colors ?? {})) {
        if (typeof value === 'string') result[key] = value
    }
    return result
}

const themes = Object.entries(vuetifyTheme.themes).map(([name, theme]) => [name, stringColors(theme.colors)] as const)

/** Every token that carries text (item quality, coins, factions, the accent, status colours). */
const TEXT_TOKENS = (colors: Colors) =>
    Object.keys(colors).filter(
        (key) => /^(quality|money|faction)-/.test(key) || ['primary', 'error', 'warning', 'success'].includes(key),
    )

/** Vuetify paints a tonal chip with the colour at 12 % opacity behind its text. */
const TONAL_ALPHA = 0.12
/** The opacity the selected faction toggle paints its colour with, read from the component. */
function toggleAlpha(): number {
    const source = readFileSync('src/components/common/FactionMultiToggle.vue', 'utf8')
    const match = /aria-pressed='true'\]\s*\{\s*background:\s*rgba\(var\(--faction\),\s*([\d.]+)\)/.exec(source)
    if (match?.[1] === undefined) throw new Error('the selected toggle background was not found')
    return Number(match[1])
}

const SURFACES = ['background', 'surface', 'surface-light'] as const

describe('design tokens', () => {
    it('uses the theme background as the browser theme colour and the first paint colour', () => {
        const html = readFileSync('index.html', 'utf8')
        const metas = [
            ...html.matchAll(/<meta name="theme-color" content="([^"]+)" media="\(prefers-color-scheme: (\w+)\)"/g),
        ]
        expect(metas.map((match) => [match[2], match[1]])).toEqual([
            ['dark', vuetifyTheme.themes.dark.colors?.['background']],
            ['light', vuetifyTheme.themes.light.colors?.['background']],
        ])
        for (const [, colors] of themes) expect(html).toContain(`background: ${colors['background'] ?? ''};`)
    })

    it('defines the same tokens in both themes', () => {
        const [dark, light] = themes.map(([, colors]) => Object.keys(colors).sort())
        expect(light).toEqual(dark)
    })

    it.each(themes)('has text tokens to check in the %s theme', (_name, colors) => {
        expect(TEXT_TOKENS(colors).length).toBeGreaterThan(15)
    })
})

describe('text contrast (4.5:1)', () => {
    describe.each(themes)('%s theme', (_name, colors) => {
        it.each(SURFACES)('every text token is readable on %s', (surface) => {
            const failing = TEXT_TOKENS(colors)
                .map((token) => [token, contrast(colors[token] ?? '', colors[surface] ?? '')] as const)
                .filter(([, ratio]) => ratio < 4.5)
                .map(([token, ratio]) => `${token} ${ratio.toFixed(2)}`)
            expect(failing).toEqual([])
        })

        it.each(['background', 'surface'] as const)(
            'every status and faction token is readable in a tonal chip on %s',
            (surface) => {
                const tokens = TEXT_TOKENS(colors).filter((token) =>
                    /^(faction|money)-|^(error|warning|success)$/.test(token),
                )
                const failing = tokens
                    .map((token) => {
                        const colour = colors[token] ?? ''
                        return [token, contrast(colour, blend(colour, colors[surface] ?? '', TONAL_ALPHA))] as const
                    })
                    .filter(([, ratio]) => ratio < 4.5)
                    .map(([token, ratio]) => `${token} ${ratio.toFixed(2)}`)
                expect(failing).toEqual([])
            },
        )

        it.each(['background', 'surface'] as const)(
            'every faction colour is readable on the selected faction toggle on %s',
            (surface) => {
                const failing = ['alliance', 'horde', 'neutral']
                    .map((faction) => {
                        const colour = colors[`faction-${faction}`] ?? ''
                        return [faction, contrast(colour, blend(colour, colors[surface] ?? '', toggleAlpha()))] as const
                    })
                    .filter(([, ratio]) => ratio < 4.5)
                    .map(([faction, ratio]) => `${faction} ${ratio.toFixed(2)}`)
                expect(failing).toEqual([])
            },
        )
    })
})

describe('item tooltip colours', () => {
    /** The tooltip paints its surface at this opacity over the page. */
    const SURFACE_ALPHA = 0.94
    const TEXT = (colors: Colors) =>
        Object.keys(colors).filter((key) => /^tooltip-(text|muted|gold|bonus|quality-)/.test(key))

    describe.each(themes)('%s theme', (_name, colors) => {
        it('has the same text and surface values in both themes', () => {
            const [, other] = themes.find(([name]) => name !== _name) ?? themes[0] ?? ['', colors]
            for (const key of [...TEXT(colors), 'tooltip-surface']) expect(colors[key]).toBe(other[key])
        })

        it.each(['background', 'surface', 'surface-light'] as const)(
            'every tooltip text colour is readable (4.5:1) on the surface laid over %s',
            (page) => {
                const surface = blend(colors['tooltip-surface'] ?? '', colors[page] ?? '', SURFACE_ALPHA)
                const failing = TEXT(colors)
                    .map((token) => [token, contrast(colors[token] ?? '', surface)] as const)
                    .filter(([, ratio]) => ratio < 4.5)
                    .map(([token, ratio]) => `${token} ${ratio.toFixed(2)}`)
                expect(failing).toEqual([])
            },
        )
    })
})

describe('item qualities', () => {
    it.each(themes)('have a page colour and a tooltip colour in the %s theme', (_name, colors) => {
        const missing = QUALITIES.flatMap((quality) =>
            [`quality-${quality.toLowerCase()}`, `tooltip-quality-${quality.toLowerCase()}`].filter(
                (token) => !/^#[0-9a-f]{6}$/.test(colors[token] ?? ''),
            ),
        )
        expect(missing).toEqual([])
    })

    it('have no colour token without a listed quality', () => {
        const listed = new Set(QUALITIES.map((quality) => quality.toLowerCase()))
        for (const [, colors] of themes) {
            const extra = Object.keys(colors)
                .flatMap((key) => /^(?:tooltip-)?quality-(.+)$/.exec(key)?.[1] ?? [])
                .filter((name) => !listed.has(name))
            expect(extra).toEqual([])
        }
    })
})
