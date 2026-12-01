import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Market } from '@/api/types'
import AppShell from '@/components/layout/AppShell.vue'
import MarketPicker from '@/components/layout/MarketPicker.vue'
import { useMarketStore } from '@/stores/market'

import { market } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

function respondWithMarkets(markets: Market[]): void {
    get.mockResolvedValue({ data: { data: markets, meta: { page: 1, size: 100, total: markets.length } } })
}

describe('MarketPicker', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('selects the first non-empty market and requests every market', async () => {
        respondWithMarkets([
            market(1, { name: 'Empty', empty: true }),
            market(2, { name: 'Alliance' }),
            market(3, { name: 'Horde' }),
        ])
        const { pinia } = await mountApp(MarketPicker)
        await flushPromises()
        expect(get).toHaveBeenCalledWith('/api/v1/markets', { params: { query: { size: 100 } } })
        expect(useMarketStore(pinia).houseId).toBe(2)
    })

    it('offers the non-empty markets with their listing counts', async () => {
        respondWithMarkets([
            market(1, { name: 'Empty', empty: true }),
            market(2, { name: 'Alliance' }),
            market(3, { name: 'Horde' }),
        ])
        const { wrapper } = await mountApp(MarketPicker)
        await flushPromises()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        const options = Array.from(document.body.querySelectorAll('.v-list-item')).map((node) => node.textContent)
        expect(options).toHaveLength(2)
        expect(options[0]).toContain('Alliance #2')
        expect(options[0]).toContain('1,500 items, 1,500 commodities')
        expect(options.join(' ')).not.toContain('Empty')
    })

    it('stores the market the user picks', async () => {
        respondWithMarkets([market(2, { name: 'Alliance' }), market(3, { name: 'Horde' })])
        const { wrapper, pinia } = await mountApp(MarketPicker)
        await flushPromises()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        const second = document.body.querySelectorAll('.v-list-item')[1]
        if (!(second instanceof HTMLElement)) throw new Error('missing option')
        second.click()
        await flushPromises()
        expect(useMarketStore(pinia).houseId).toBe(3)
    })

    it('shows why the markets could not be loaded', async () => {
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        const { wrapper } = await mountApp(MarketPicker)
        await flushPromises()
        expect(wrapper.text()).toContain('The service is unavailable')
    })
})

describe('AppShell', () => {
    beforeEach(() => {
        get.mockReset()
        respondWithMarkets([market(2, { name: 'Alliance' })])
    })

    it('links the pages and renders the current one', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/items' })
        await flushPromises()
        const links = wrapper.findAll('nav a').map((link) => link.attributes('href'))
        expect(links).toEqual(['/deals', '/items', '/scans'])
        expect(wrapper.text()).toContain('This page is not available yet.')
    })
})

describe('AppShell navigation', () => {
    beforeEach(() => {
        get.mockReset()
        respondWithMarkets([market(2, { name: 'Alliance' })])
    })

    it('has a navigation landmark with real links and marks the current page', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/scans' })
        await flushPromises()
        const nav = wrapper.get('nav')
        expect(nav.attributes('aria-label')).toBe('Main navigation')
        expect(nav.findAll('a').map((link) => link.attributes('href'))).toEqual(['/deals', '/items', '/scans'])
        expect(nav.get('a[aria-current="page"]').text()).toBe('Scans')
    })

    it('offers a skip link to the main content', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/deals' })
        await flushPromises()
        const skip = wrapper.get('a.skip-link')
        expect(skip.attributes('href')).toBe('#main')
        expect(wrapper.get('main').attributes('id')).toBe('main')
    })

    it('sets the document title per route', async () => {
        const { router } = await mountApp(AppShell, { route: '/scans' })
        await flushPromises()
        expect(document.title).toBe('Scans · rauction')
        await router.push('/items')
        await flushPromises()
        expect(document.title).toBe('Items · rauction')
    })
})
