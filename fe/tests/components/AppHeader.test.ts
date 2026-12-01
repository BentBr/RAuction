import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import AppShell from '@/components/layout/AppShell.vue'
import source from '@/components/layout/AppHeader.vue?raw'
import pickerSource from '@/components/layout/RulesetPicker.vue?raw'

import { respondByPath } from '../helpers/api'
import { ruleset } from '../helpers/fixtures'
import { mountApp, withRuleset } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

async function mountShell(route = '/deals') {
    localStorage.setItem('rauction.ruleset', 'pvp')
    const result = await mountApp(AppShell, { route: withRuleset(route, 'pvp') })
    await flushPromises()
    return result
}

describe('app header', () => {
    beforeEach(() => {
        get.mockReset()
        respondByPath(get, {
            rulesets: [ruleset('pvp', { name: 'PvP', lastScanAt: '2026-12-01T14:21:00Z' })],
        })
    })

    it('puts the navigation, the centred title and the tools in that order', async () => {
        const { wrapper } = await mountShell()
        const parts = wrapper.findAll('.app-header__grid > *').map((part) => part.classes()[0])
        expect(parts).toEqual(['app-header__nav', 'app-header__brand', 'app-header__tools'])
        expect(wrapper.find('.app-header__tools .ruleset-picker').exists()).toBe(true)
        expect(wrapper.find('.app-header__tools .theme-switch').exists()).toBe(true)
    })

    it('titles the app RAuction and links it to the start page of the chosen ruleset', async () => {
        const { wrapper } = await mountShell('/items')
        const title = wrapper.get('.app-header__title')
        expect(title.text()).toBe('RAuction')
        expect(title.element.tagName).toBe('A')
        expect(title.attributes('href')).toBe('/deals?ruleset=pvp')
        expect(wrapper.get('nav').find('.app-header__title').exists()).toBe(false)
    })

    it('shows the tagline under the title', async () => {
        const { wrapper } = await mountShell()
        expect(wrapper.get('.app-header__tagline').text()).toBe('Auction house prices for World of Warcraft: Forever')
    })

    it('shows the ruleset status on the data pages but not on health', async () => {
        const deals = await mountShell('/deals')
        expect(deals.wrapper.get('.ruleset-status').text()).toMatch(/^Last scan/)
        const health = await mountShell('/health')
        expect(health.wrapper.find('.ruleset-status').exists()).toBe(false)
    })

    it('keeps the title centred at every width: the same three columns, no offset', () => {
        const base = source.slice(0, source.indexOf('@media'))
        expect(base).toMatch(/grid-template-columns: minmax\(0, 1fr\) auto minmax\(0, 1fr\)/)
        const queries = source.slice(source.indexOf('@media'))
        expect(queries).not.toMatch(/grid-template-columns/)
        expect(queries).not.toMatch(/\.app-header__brand/)
        expect(queries).not.toMatch(/padding-left/)
    })

    it('gives the picker a full-width row of its own on a phone, between the title and the navigation', () => {
        const phone = source.slice(source.indexOf('@media (max-width: 599px)'))
        expect(phone).toMatch(/grid-template-areas:\s*'\. brand theme'\s*'picker picker picker'\s*'nav nav nav'/)
        expect(phone).toMatch(/\.app-header__tools \{[^}]*display: contents/)
        expect(phone).not.toMatch(/max-width: 280px|text-overflow/)
    })

    it('shortens the picker, with an ellipsis, only where it shares a row with the title', () => {
        const shared = source.slice(source.indexOf('@media (min-width: 600px)'))
        expect(shared).toMatch(/\.app-header__picker \{[^}]*min-width: 0/)
        expect(shared).toMatch(/\.app-header__picker \{[^}]*max-width: 280px/)
        expect(shared).toMatch(/text-overflow: ellipsis/)
        expect(pickerSource).not.toMatch(/max-width|text-overflow/)
    })

    it('keeps the focus order: navigation, title, picker, theme switch, with no positive tabindex', async () => {
        const { wrapper } = await mountShell()
        const header = wrapper.get('.app-header').element
        const stops = [...header.querySelectorAll<HTMLElement>('a[href], input, button')]
        const names = stops.map((stop) =>
            stop.matches('nav a, nav button') ? 'nav' : stop.matches('.app-header__title') ? 'title' : stop.tagName,
        )
        expect(names.indexOf('nav')).toBe(0)
        expect(names.lastIndexOf('nav')).toBeLessThan(names.indexOf('title'))
        expect(names.indexOf('title')).toBeLessThan(names.indexOf('INPUT'))
        expect(names.indexOf('INPUT')).toBeLessThan(names.indexOf('BUTTON', names.indexOf('INPUT')))
        for (const stop of header.querySelectorAll('[tabindex]')) {
            expect(Number(stop.getAttribute('tabindex'))).toBeLessThanOrEqual(0)
        }
    })

    it('moves the navigation to its own row and hides the tagline on a narrow screen', () => {
        expect(source).toMatch(/@media \(max-width: 959px\)/)
        expect(source).toMatch(/grid-template-areas:\s*'\. brand tools'\s*'nav nav nav'/)
        expect(source).toMatch(/\.app-header__tagline \{[^}]*display: none/)
    })
})
