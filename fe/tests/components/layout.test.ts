import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Ruleset } from '@/api/types'
import AppShell from '@/components/layout/AppShell.vue'
import RulesetPicker from '@/components/layout/RulesetPicker.vue'
import { useRulesetStore } from '@/stores/ruleset'

import { respondByPath } from '../helpers/api'
import { health, ruleset, rulesetMarket } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const emptyRuleset = ruleset('roleplay', {
    name: 'Roleplay',
    markets: [rulesetMarket('alliance', { empty: true })],
})

function respondWithRulesets(rulesets: Ruleset[]): void {
    respondByPath(get, { rulesets })
}

describe('RulesetPicker', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('selects the first ruleset with listings and requests every ruleset', async () => {
        respondWithRulesets([emptyRuleset, ruleset('pvp', { name: 'PvP' }), ruleset('normal', { name: 'Normal' })])
        const { pinia } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(get).toHaveBeenCalledWith('/api/v1/rulesets', { params: { query: { size: 100 } } })
        expect(useRulesetStore(pinia).rulesetKey).toBe('pvp')
    })

    it('offers the rulesets with listings, showing their total listings', async () => {
        respondWithRulesets([emptyRuleset, ruleset('pvp', { name: 'PvP' }), ruleset('normal', { name: 'Normal' })])
        const { wrapper } = await mountApp(RulesetPicker)
        await flushPromises()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        const options = Array.from(document.body.querySelectorAll('.v-list-item')).map((node) => node.textContent)
        expect(options).toHaveLength(2)
        expect(options[0]).toContain('PvP')
        expect(options[0]).toContain('4,500 listings')
        expect(options.join(' ')).not.toContain('Roleplay')
    })

    it('stores the ruleset the user picks', async () => {
        respondWithRulesets([ruleset('pvp', { name: 'PvP' }), ruleset('normal', { name: 'Normal' })])
        const { wrapper, pinia } = await mountApp(RulesetPicker)
        await flushPromises()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        const second = document.body.querySelectorAll('.v-list-item')[1]
        if (!(second instanceof HTMLElement)) throw new Error('missing option')
        second.click()
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBe('normal')
    })

    it('says so when no ruleset has data', async () => {
        respondWithRulesets([emptyRuleset])
        const { wrapper, pinia } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBeNull()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        expect(document.body.textContent).toContain('No ruleset has data yet.')
    })

    it('shows why the rulesets could not be loaded', async () => {
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        const { wrapper } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(wrapper.text()).toContain('The service is unavailable')
    })
})

describe('AppShell', () => {
    beforeEach(() => {
        get.mockReset()
        respondByPath(get, { rulesets: [ruleset('pvp', { name: 'PvP' })], health: health() })
    })

    it('links the pages and renders the current one', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/items' })
        await flushPromises()
        const links = wrapper.findAll('nav a').map((link) => link.attributes('href'))
        expect(links).toEqual(['/deals', '/items', '/scans', '/health'])
        expect(wrapper.text()).toContain('This page is not available yet.')
    })

    it('has a navigation landmark with real links and marks the current page', async () => {
        const { wrapper } = await mountApp(AppShell, { route: '/scans' })
        await flushPromises()
        const nav = wrapper.get('nav')
        expect(nav.attributes('aria-label')).toBe('Main navigation')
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
        await router.push('/health')
        await flushPromises()
        expect(document.title).toBe('Health · rauction')
    })
})
