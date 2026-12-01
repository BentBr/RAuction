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

    it('keeps the title centred at every width: the same three columns on a phone, no offset', () => {
        const phone = source.slice(source.indexOf('@media (max-width: 959px)'))
        expect(source.slice(0, source.indexOf('@media'))).toMatch(
            /grid-template-columns: minmax\(0, 1fr\) auto minmax\(0, 1fr\)/,
        )
        expect(phone).not.toMatch(/grid-template-columns/)
        expect(phone).not.toMatch(/padding-left/)
        expect(phone).not.toMatch(/justify-self/)
    })

    it('lets the ruleset picker shrink and ellipsises a long name', () => {
        expect(pickerSource).toMatch(/\.ruleset-picker \{\s*min-width: 0/)
        expect(pickerSource).toMatch(/text-overflow: ellipsis/)
    })

    it('moves the navigation to its own row and hides the tagline on a narrow screen', () => {
        expect(source).toMatch(/@media \(max-width: 959px\)/)
        expect(source).toMatch(/grid-template-areas:\s*'\. brand tools'\s*'nav nav nav'/)
        expect(source).toMatch(/\.app-header__tagline \{[^}]*display: none/)
    })
})
