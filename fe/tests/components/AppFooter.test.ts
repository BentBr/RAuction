import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import AppFooter from '@/components/layout/AppFooter.vue'
import AppShell from '@/components/layout/AppShell.vue'

import { respondByPath } from '../helpers/api'
import { ruleset } from '../helpers/fixtures'
import { mountApp, withRuleset } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

describe('AppFooter', () => {
    afterEach(() => {
        vi.useRealTimers()
    })

    it('links the company in a new tab without handing over the opener', async () => {
        const { wrapper } = await mountApp(AppFooter)
        const company = wrapper.get('.app-footer__company')
        expect(company.text()).toBe('Slothlike')
        expect(company.attributes('href')).toBe('https://slothlike.eu')
        expect(company.attributes('target')).toBe('_blank')
        expect(company.attributes('rel')).toContain('noopener')
    })

    it('reads the year from the clock it is given', async () => {
        const { wrapper } = await mountApp(AppFooter, { props: { now: new Date(2031, 5, 15, 12).getTime() } })
        expect(wrapper.get('.app-footer__copyright').text()).toBe('© 2031 Slothlike. All rights reserved.')
    })

    it('follows the app clock across a year change', async () => {
        vi.useFakeTimers({
            toFake: ['Date', 'setInterval', 'clearInterval'],
            now: new Date(2026, 11, 31, 23, 59, 30).getTime(),
        })
        const { wrapper } = await mountApp(AppFooter)
        expect(wrapper.get('.app-footer__copyright').text()).toContain('© 2026')
        await vi.advanceTimersByTimeAsync(60_000)
        expect(wrapper.get('.app-footer__copyright').text()).toContain('© 2027')
    })

    it('links the source code in a new tab, with the heart as decoration', async () => {
        const { wrapper } = await mountApp(AppFooter)
        const source = wrapper.get('.app-footer__source')
        expect(source.attributes('href')).toBe('https://github.com/BentBr/RAuction')
        expect(source.attributes('target')).toBe('_blank')
        expect(source.attributes('rel')).toContain('noopener')
        expect(source.text().replace(/\s+/g, ' ')).toBe('Open source ❤')
        expect(source.attributes('aria-label')).toBe('Source code of RAuction on GitHub (opens in a new tab)')
        expect(source.get('span').attributes('aria-hidden')).toBe('true')
    })

    it('says what it is built with, with a decorative icon before each name', async () => {
        const { wrapper } = await mountApp(AppFooter)
        expect(wrapper.get('.app-footer__stack').text().replace(/\s+/g, ' ')).toBe('Built with Rust and Vue.js')
        const icons = wrapper.findAll('.app-footer__icon')
        expect(icons).toHaveLength(2)
        for (const icon of icons) {
            expect(icon.element.tagName).toBe('IMG')
            expect(icon.attributes('alt')).toBe('')
            expect(icon.attributes('src')).toBeTruthy()
        }
        expect(icons[0]?.attributes('src')).not.toBe(icons[1]?.attributes('src'))
    })

    it('has a thin top border, small muted text, a wrapping layout and an icon sized to the text', async () => {
        const source = (await import('@/components/layout/AppFooter.vue?raw')).default
        expect(source).toMatch(/border-top: 1px solid/)
        expect(source).toMatch(/font-size: 13px/)
        expect(source).toMatch(/flex-wrap: wrap/)
        expect(source).toMatch(/height: 1\.2em/)
        expect(source).toMatch(/\.app-footer__company \{[^}]*text-decoration: underline/)
        expect(source).toMatch(/CC0/)
        expect(source).toContain('@/assets/brand/ferris.svg')
        expect(source).toContain('@/assets/brand/vue.svg')
    })
})

describe('footer on every page', () => {
    beforeEach(() => {
        get.mockReset()
        respondByPath(get, { rulesets: [ruleset('pvp')] })
        localStorage.setItem('rauction.ruleset', 'pvp')
    })

    it.each(['/deals', '/health'])('shows below the content on %s', async (route) => {
        const { wrapper } = await mountApp(AppShell, { route: withRuleset(route, 'pvp') })
        await flushPromises()
        const footer = wrapper.get('footer.app-footer')
        const main = wrapper.get('main')
        expect(main.element.compareDocumentPosition(footer.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
        expect(footer.text()).toContain('Slothlike')
    })
})
