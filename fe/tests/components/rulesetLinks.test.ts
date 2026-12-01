import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { RulesetDeal } from '@/api/types'
import AppShell from '@/components/layout/AppShell.vue'
import ItemName from '@/components/items/ItemName.vue'

import { respondByPath } from '../helpers/api'
import { health, ruleset, rulesetDeal, rulesetItem } from '../helpers/fixtures'
import { dealsBody } from '../helpers/dealsPage'
import { respondItems } from '../helpers/itemsList'
import { mountApp, withRuleset } from '../helpers/mount'
import DealsView from '@/views/DealsView.vue'
import ItemsView from '@/views/ItemsView.vue'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

/** The path and query of a rendered `href`. */
function parts(href: string | undefined): { path: string; query: Record<string, string> } {
    const url = new URL(href ?? '', 'http://x')
    return { path: url.pathname, query: Object.fromEntries(url.searchParams) }
}

describe('links to ruleset pages carry the ruleset', () => {
    beforeEach(() => {
        get.mockReset()
        localStorage.clear()
        localStorage.setItem('rauction.ruleset', 'normal')
        respondByPath(get, { rulesets: [ruleset('pvp'), ruleset('normal')], health: health() })
    })

    it('puts the ruleset into the navigation links of the ruleset pages but not into health', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/items?ruleset=normal' })
        await flushPromises()
        const hrefs = wrapper.findAll('nav a').map((link) => link.attributes('href'))
        expect(hrefs).toEqual(['/deals?ruleset=normal', '/items?ruleset=normal', '/scans?ruleset=normal', '/health'])
    })

    it('follows the chosen ruleset when it changes', async () => {
        const { wrapper, pinia } = await mountApp(AppShell, { route: '/items?ruleset=normal' })
        await flushPromises()
        const { useRulesetStore } = await import('@/stores/ruleset')
        useRulesetStore(pinia).setRuleset('pvp')
        await vi.waitFor(() => {
            expect(wrapper.findAll('nav a')[0]?.attributes('href')).toBe('/deals?ruleset=pvp')
        })
    })

    it('keeps the variant and faction of an item link next to the ruleset', async () => {
        const { wrapper } = await mountApp(ItemName, {
            props: { itemId: 7, name: 'Sword', quality: 'EPIC', iconUrl: null, variant: 'b:5', faction: 'horde' },
        })
        expect(parts(wrapper.get('a').attributes('href'))).toEqual({
            path: '/items/7',
            query: { variant: 'b:5', faction: 'horde', ruleset: 'normal' },
        })
    })

    it('leaves a link alone when no ruleset is chosen or the address already names one', async () => {
        localStorage.clear()
        const { wrapper } = await mountApp(ItemName, {
            props: { itemId: 7, name: 'Sword', quality: 'EPIC', iconUrl: null },
        })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7')
    })

    it('links every item of the item list with the ruleset', async () => {
        respondItems(get, [rulesetItem(7, { alliance: 100 }), rulesetItem(8, { horde: 100 })])
        const { wrapper } = await mountApp(ItemsView, { route: withRuleset('/items', 'normal') })
        await flushPromises()
        const hrefs = wrapper.findAll('tbody a').map((link) => link.attributes('href'))
        expect(hrefs).toEqual(['/items/7?ruleset=normal', '/items/8?ruleset=normal'])
    })

    it('links every deal with the ruleset, the variant and the deal house', async () => {
        const deals: RulesetDeal[] = [rulesetDeal(7, { faction: 'horde', variant: 'b:5' })]
        get.mockResolvedValue({ data: dealsBody(deals) })
        const { wrapper } = await mountApp(DealsView, { route: withRuleset('/deals', 'normal') })
        await flushPromises()
        expect(parts(wrapper.get('tbody a').attributes('href'))).toEqual({
            path: '/items/7',
            query: { variant: 'b:5', faction: 'horde', ruleset: 'normal' },
        })
    })

    it('takes the ruleset from the address while the list has not loaded, not from the stored one', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        get.mockImplementation(() => new Promise(() => undefined))
        const { wrapper } = await mountApp(AppShell, { route: '/items?ruleset=normal' })
        await flushPromises()
        expect(wrapper.findAll('nav a').map((link) => link.attributes('href'))).toEqual([
            '/deals?ruleset=normal',
            '/items?ruleset=normal',
            '/scans?ruleset=normal',
            '/health',
        ])
    })

    it('falls back to the stored ruleset on a page without one in its address', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        get.mockImplementation(() => new Promise(() => undefined))
        const { wrapper } = await mountApp(AppShell, { route: '/health' })
        await flushPromises()
        expect(wrapper.findAll('nav a')[0]?.attributes('href')).toBe('/deals?ruleset=pvp')
    })
})
