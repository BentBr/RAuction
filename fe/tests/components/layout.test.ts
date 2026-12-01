import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'

import { ApiError } from '@/api/errors'
import type { Ruleset } from '@/api/types'
import AppShell from '@/components/layout/AppShell.vue'
import RulesetPicker from '@/components/layout/RulesetPicker.vue'
import { useRulesetQueryReset } from '@/composables/useRulesetQueryReset'
import { useRulesetStore } from '@/stores/ruleset'
import { useThemeStore } from '@/stores/theme'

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

    it('says "1 listing" for a single listing', async () => {
        const single = ruleset('pvp', {
            name: 'PvP',
            markets: [rulesetMarket('alliance', { items: 1, commodities: 0 })],
        })
        respondWithRulesets([single])
        const { wrapper } = await mountApp(RulesetPicker)
        await flushPromises()
        await wrapper.get('.v-field').trigger('mousedown')
        await flushPromises()
        const options = Array.from(document.body.querySelectorAll('.v-list-item')).map((node) => node.textContent)
        expect(options[0]).toContain('1 listing')
        expect(options[0]).not.toContain('1 listings')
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
        await vi.waitFor(() => {
            expect(useRulesetStore(pinia).rulesetKey).toBe('normal')
        })
    })

    it('keeps the selection and reports it when the change cannot be made', async () => {
        respondWithRulesets([ruleset('pvp', { name: 'PvP' }), ruleset('normal', { name: 'Normal' })])
        localStorage.setItem('rauction.ruleset', 'pvp')
        const unhandled = vi.fn()
        process.on('unhandledRejection', unhandled)
        try {
            const { wrapper, pinia, router } = await mountApp(RulesetPicker, { route: '/items?page=2' })
            await flushPromises()
            vi.spyOn(router, 'replace').mockRejectedValue(new Error('navigation failed'))
            wrapper.findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', 'normal')
            await flushPromises()
            expect(useRulesetStore(pinia).rulesetKey).toBe('pvp')
            expect(wrapper.text()).toContain('Could not switch the ruleset. Try again.')
            expect(unhandled).not.toHaveBeenCalled()
        } finally {
            process.off('unhandledRejection', unhandled)
        }
    })

    it('keeps the stored ruleset while the list is still loading and after it arrives', async () => {
        localStorage.setItem('rauction.ruleset', 'normal')
        let release: (value: unknown) => void = () => {}
        get.mockReturnValue(new Promise((resolve) => (release = resolve)))
        const { pinia } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBe('normal')
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
        const list = [ruleset('pvp'), ruleset('normal')]
        release({ data: { data: list, meta: { page: 1, size: 100, total: 2 } } })
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBe('normal')
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
    })

    it('keeps the stored ruleset when the list cannot be loaded', async () => {
        localStorage.setItem('rauction.ruleset', 'normal')
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        const { pinia } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBe('normal')
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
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
        const { wrapper } = await mountApp(AppShell, { route: '/deals' })
        await flushPromises()
        const links = wrapper.findAll('nav a').map((link) => link.attributes('href'))
        expect(links).toEqual(['/deals?ruleset=pvp', '/items?ruleset=pvp', '/scans?ruleset=pvp', '/health'])
        expect(wrapper.get('h1').text()).toBe('Suggested buys')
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

    it('moves focus to the main content with the skip link and leaves the address alone', async () => {
        const { wrapper, router } = await mountApp(AppShell, { route: '/items?ruleset=pvp&page=2' })
        await flushPromises()
        await wrapper.get('a.skip-link').trigger('click')
        expect(document.activeElement).toBe(wrapper.get('main').element)
        expect(router.currentRoute.value.hash).toBe('')
        expect(router.currentRoute.value.fullPath).toBe('/items?ruleset=pvp&page=2')
        expect(window.location.hash).toBe('')
    })

    it('labels the ruleset picker and keeps the label once a ruleset is chosen', async () => {
        respondWithRulesets([ruleset('pvp', { name: 'PvP' })])
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(wrapper.text()).toContain('PvP')
        expect(wrapper.get('label.v-label').text()).toBe('Ruleset')
        expect(wrapper.find('.v-field--active, .v-field--dirty').exists()).toBe(true)
    })

    it('names the picker after the selected ruleset, and by its label alone before one is chosen', async () => {
        const name = (wrapper: Awaited<ReturnType<typeof mountApp>>['wrapper']) => {
            const id = wrapper.get('input[role="combobox"]').attributes('aria-labelledby') ?? ''
            return wrapper.element.querySelector(`[id="${id}"]`)?.textContent
        }
        respondWithRulesets([ruleset('pvp', { name: 'PvP' })])
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper } = await mountApp(RulesetPicker)
        await flushPromises()
        expect(name(wrapper)).toBe('Ruleset: PvP')

        localStorage.clear()
        get.mockReset()
        get.mockReturnValue(new Promise(() => undefined))
        const waiting = await mountApp(RulesetPicker)
        expect(name(waiting.wrapper)).toBe('Ruleset')
    })

    it('sets the document title per route', async () => {
        const { router } = await mountApp(AppShell, { route: '/scans' })
        await flushPromises()
        expect(document.title).toBe('Scans · RAuction')
        await router.push('/health')
        await flushPromises()
        expect(document.title).toBe('Health · RAuction')
    })
})

describe('AppShell ruleset change', () => {
    beforeEach(() => {
        get.mockReset()
        respondByPath(get, { rulesets: [ruleset('pvp'), ruleset('normal')], health: health() })
    })

    it('starts the new ruleset on its first page with its default faction and variant', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(AppShell, {
            route: '/scans?page=2&faction=horde&variant=b%3A5&size=25',
        })
        await flushPromises()
        choose(wrapper, 'normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ size: '25', ruleset: 'normal' })
        })
    })

    function choose(wrapper: Awaited<ReturnType<typeof mountApp>>['wrapper'], key: string): void {
        wrapper.findComponent(RulesetPicker).findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', key)
    }

    it('resets page and faction of the suggested buys when another ruleset is picked', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(AppShell, { route: '/deals?page=3&faction=horde&size=25' })
        await flushPromises()
        choose(wrapper, 'normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ size: '25', ruleset: 'normal' })
        })
    })

    it('drops the faction selection of the item list when another ruleset is picked', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(AppShell, { route: '/items?factions=horde&quality=RARE' })
        await flushPromises()
        choose(wrapper, 'normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ quality: 'RARE', ruleset: 'normal' })
        })
    })

    it('clears the old ruleset keys after the user moved to another page', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(AppShell, { route: '/deals' })
        await flushPromises()
        await router.push('/items?page=2&faction=horde')
        await flushPromises()
        choose(wrapper, 'normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
        })
    })

    it('moves the address to the stored ruleset and clears the old ruleset keys when the stored one changes', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { router, pinia } = await mountApp(AppShell, { route: '/deals' })
        await flushPromises()
        await router.push('/scans?page=3&variant=b%3A5&size=25')
        await flushPromises()
        useRulesetStore(pinia).setRuleset('normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ size: '25', ruleset: 'normal' })
        })
    })

    it('never asks for the new ruleset with the old page number', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(AppShell, { route: '/items?page=2' })
        await flushPromises()
        get.mockClear()
        choose(wrapper, 'normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
        })
        await flushPromises()
        const itemCalls = get.mock.calls.filter(([path]) => path === '/api/v1/rulesets/{key}/items')
        const forNormal = itemCalls.filter(([, options]) => options.params.path.key === 'normal')
        expect(forNormal.length).toBeGreaterThan(0)
        expect(forNormal.every(([, options]) => options.params.query.page === 1)).toBe(true)
    })

    it('keeps the URL on the first selection and when the same ruleset is chosen again', async () => {
        const { router, pinia } = await mountApp(AppShell, { route: '/scans?page=2&faction=horde' })
        await flushPromises()
        expect(useRulesetStore(pinia).rulesetKey).toBe('pvp')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ page: '2', faction: 'horde', ruleset: 'pvp' })
        })
        useRulesetStore(pinia).setRuleset('pvp')
        await flushPromises()
        expect(router.currentRoute.value.query).toEqual({ page: '2', faction: 'horde', ruleset: 'pvp' })
    })

    it('leaves an address without a ruleset to the address sync, whatever the store does', async () => {
        const Reset = defineComponent({
            setup() {
                useRulesetQueryReset()
                return () => h('div')
            },
        })
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { router, pinia } = await mountApp(Reset, { route: '/scans?size=25' })
        const replace = vi.spyOn(router, 'replace')
        useRulesetStore(pinia).setRuleset('normal')
        await flushPromises()
        expect(replace).not.toHaveBeenCalled()
        expect(router.currentRoute.value.query).toEqual({ size: '25' })
    })
})

describe('theme switch', () => {
    beforeEach(() => {
        get.mockReset()
        respondByPath(get, { rulesets: [ruleset('pvp')], health: health() })
    })

    function switchButton(wrapper: Awaited<ReturnType<typeof mountApp>>['wrapper']) {
        return wrapper.get('button.theme-switch')
    }

    it('offers the other theme and switches the app, the page background and the browser colour', async () => {
        localStorage.setItem('rauction.theme', 'dark')
        const meta = document.createElement('meta')
        meta.name = 'theme-color'
        document.head.append(meta)
        const { wrapper, pinia } = await mountApp(AppShell, { route: '/deals' })
        await flushPromises()
        const button = switchButton(wrapper)
        expect(button.attributes('aria-label')).toBe('Switch to the light theme')
        expect(wrapper.get('.v-application').classes()).toContain('v-theme--dark')
        expect(meta.getAttribute('content')).toBe('#0f1114')
        await button.trigger('click')
        await flushPromises()
        expect(useThemeStore(pinia).theme).toBe('light')
        expect(localStorage.getItem('rauction.theme')).toBe('light')
        expect(wrapper.get('.v-application').classes()).toContain('v-theme--light')
        expect(switchButton(wrapper).attributes('aria-label')).toBe('Switch to the dark theme')
        expect(meta.getAttribute('content')).toBe('#f4f5f7')
        expect(document.documentElement.style.backgroundColor).not.toBe('')
        meta.remove()
    })
})
