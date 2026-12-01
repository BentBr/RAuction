import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'

import { beforeEach, describe, expect, it } from 'vitest'

import { vuetifyTheme } from '@/design-system/theme'

const script = readFileSync('public/theme-init.js', 'utf8')

function run(): void {
    runInNewContext(script, { window, document })
}

function addMetas(): HTMLMetaElement[] {
    return [0, 1].map(() => {
        const meta = document.createElement('meta')
        meta.name = 'theme-color'
        meta.content = '#000000'
        document.head.append(meta)
        return meta
    })
}

describe('theme-init.js', () => {
    beforeEach(() => {
        document.documentElement.removeAttribute('style')
        document.head.querySelectorAll('meta[name="theme-color"]').forEach((meta) => {
            meta.remove()
        })
    })

    it.each(['dark', 'light'] as const)('paints the stored %s theme with the background token', (name) => {
        const metas = addMetas()
        localStorage.setItem('rauction.theme', name)
        run()
        const background = vuetifyTheme.themes[name].colors?.['background']
        if (typeof background !== 'string') throw new Error('the theme has no background token')
        const painted = document.documentElement.style.backgroundColor
        const probe = document.createElement('div')
        probe.style.backgroundColor = background
        expect(painted).toBe(probe.style.backgroundColor)
        expect(metas.map((meta) => meta.content)).toEqual([background, background])
    })

    it('leaves the page to the system setting without a stored choice or with junk', () => {
        const metas = addMetas()
        run()
        localStorage.setItem('rauction.theme', 'purple')
        run()
        expect(document.documentElement.style.backgroundColor).toBe('')
        expect(metas.map((meta) => meta.content)).toEqual(['#000000', '#000000'])
    })

    it('does not throw when storage is blocked', () => {
        const original = Object.getOwnPropertyDescriptor(window, 'localStorage')
        Object.defineProperty(window, 'localStorage', {
            configurable: true,
            get: () => {
                throw new Error('blocked')
            },
        })
        try {
            expect(run).not.toThrow()
        } finally {
            if (original) Object.defineProperty(window, 'localStorage', original)
        }
    })

    it('is loaded by the page as a synchronous script of the same origin', () => {
        const html = readFileSync('index.html', 'utf8')
        expect(html).toMatch(/<script src="\/theme-init\.js"><\/script>/)
        expect(html.indexOf('/theme-init.js')).toBeLessThan(html.indexOf('/src/main.ts'))
    })
})
