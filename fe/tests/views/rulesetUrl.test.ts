import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import AppShell from '@/components/layout/AppShell.vue'
import RulesetPicker from '@/components/layout/RulesetPicker.vue'
import { useRulesetStore } from '@/stores/ruleset'

import { DEAL_SETTINGS, ruleset } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const ITEMS = '/api/v1/rulesets/{key}/items'
const RULESETS = [ruleset('pvp', { name: 'PvP' }), ruleset('normal', { name: 'Normal' })]

function respond(): void {
    get.mockImplementation((path: string) => {
        const list = path === '/api/v1/rulesets' ? RULESETS : []
        return Promise.resolve({
            data: { data: list, meta: { page: 1, size: 50, total: list.length }, settings: DEAL_SETTINGS },
        })
    })
}

function itemKeys(): string[] {
    return get.mock.calls
        .filter(([path]) => path === ITEMS)
        .map(([, options]) => (options as { params: { path: { key: string } } }).params.path.key)
}

async function open(route: string, stored: string | null = 'pvp') {
    if (stored !== null) localStorage.setItem('rauction.ruleset', stored)
    const result = await mountApp(AppShell, { route })
    await flushPromises()
    await vi.dynamicImportSettled()
    await flushPromises()
    return { ...result, store: useRulesetStore(result.pinia) }
}

describe('the ruleset in the address', () => {
    beforeEach(() => {
        get.mockReset()
        localStorage.clear()
        respond()
    })

    it('takes a valid ruleset from a deep link over the stored one and stores it', async () => {
        const { router, store } = await open('/items?ruleset=normal')
        expect(store.rulesetKey).toBe('normal')
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
        expect(itemKeys()).toEqual(['normal'])
    })

    it('replaces an unknown ruleset by the stored one and says so, with no request for the unknown one', async () => {
        const { router, wrapper } = await open('/items?ruleset=nowhere&page=2')
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'pvp', page: '2' })
        expect(wrapper.text()).toContain('The ruleset in this link is not available here. Showing PvP.')
        expect(itemKeys()).not.toContain('nowhere')
        await wrapper.get('.v-alert__close button').trigger('click')
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('treats a repeated ruleset key as unavailable', async () => {
        const { router } = await open('/items?ruleset=normal&ruleset=pvp')
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'pvp' })
    })

    it('writes the stored ruleset into an address without one, replacing the entry instead of adding one', async () => {
        localStorage.setItem('rauction.ruleset', 'normal')
        const result = await mountApp(AppShell, { route: '/items' })
        const push = vi.spyOn(result.router, 'push')
        const replace = vi.spyOn(result.router, 'replace')
        await vi.waitFor(() => {
            expect(result.router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
        })
        expect(replace).toHaveBeenCalledWith({ query: { ruleset: 'normal' } })
        expect(push).not.toHaveBeenCalled()
        expect(result.wrapper.text()).not.toContain('not available here')
    })

    it('uses the first selectable ruleset when none is stored', async () => {
        const { router, store } = await open('/deals', null)
        expect(store.rulesetKey).toBe('pvp')
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'pvp' })
    })

    it('falls back to the first selectable ruleset without a notice when the stored one is not listed', async () => {
        const { router, store, wrapper } = await open('/deals', 'gone')
        expect(store.rulesetKey).toBe('pvp')
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'pvp' })
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('changes only the store when the picker is used on the health page', async () => {
        const { router, store, wrapper } = await open('/health')
        wrapper.findComponent(RulesetPicker).findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', 'normal')
        await vi.waitFor(() => {
            expect(store.rulesetKey).toBe('normal')
        })
        expect(router.currentRoute.value.fullPath).toBe('/health')
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
    })

    it('requests nothing before the ruleset list has loaded', async () => {
        get.mockImplementation(() => new Promise(() => undefined))
        const { router } = await open('/items?ruleset=normal')
        expect(itemKeys()).toEqual([])
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
    })

    it('keeps the ruleset when moving between ruleset pages and leaves health clean', async () => {
        const { router } = await open('/items?ruleset=normal')
        await router.push('/scans')
        await flushPromises()
        expect(router.currentRoute.value.fullPath).toBe('/scans?ruleset=normal')
        await router.push('/health')
        await flushPromises()
        expect(router.currentRoute.value.fullPath).toBe('/health')
        await router.push('/deals?min_sold=3')
        await flushPromises()
        expect(router.currentRoute.value.query).toEqual({ min_sold: '3', ruleset: 'normal' })
    })

    it('opens health without a ruleset when the visit starts there', async () => {
        const { router } = await open('/health')
        expect(router.currentRoute.value.fullPath).toBe('/health')
    })

    it('changes the address, the store and the storage with the picker and resets the list keys', async () => {
        const { router, store, wrapper } = await open('/items?ruleset=pvp&page=3&faction=horde')
        wrapper.findComponent(RulesetPicker).findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', 'normal')
        await vi.waitFor(() => {
            expect(store.rulesetKey).toBe('normal')
        })
        expect(router.currentRoute.value.query).toEqual({ ruleset: 'normal' })
        expect(localStorage.getItem('rauction.ruleset')).toBe('normal')
        expect(itemKeys().at(-1)).toBe('normal')
    })

    it('follows the address on back and forward across a ruleset change, keeping its other keys', async () => {
        const { router, store } = await open('/items?ruleset=pvp')
        await router.push('/items?ruleset=normal&page=2')
        await flushPromises()
        expect(store.rulesetKey).toBe('normal')
        router.back()
        await vi.waitFor(() => {
            expect(store.rulesetKey).toBe('pvp')
        })
        router.forward()
        await vi.waitFor(() => {
            expect(store.rulesetKey).toBe('normal')
        })
        expect(router.currentRoute.value.fullPath).toBe('/items?ruleset=normal&page=2')
        expect(itemKeys().at(-1)).toBe('normal')
    })

    it('removes the notice when the user picks a ruleset', async () => {
        const { wrapper, store } = await open('/items?ruleset=nowhere')
        expect(wrapper.text()).toContain('not available here')
        wrapper.findComponent(RulesetPicker).findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', 'normal')
        await vi.waitFor(() => {
            expect(store.rulesetKey).toBe('normal')
        })
        await flushPromises()
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('removes the notice when the user picks the ruleset it names again', async () => {
        const { wrapper } = await open('/items?ruleset=nowhere')
        expect(wrapper.text()).toContain('Showing PvP')
        wrapper.findComponent(RulesetPicker).findComponent({ name: 'VSelect' }).vm.$emit('update:modelValue', 'pvp')
        await flushPromises()
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('removes the notice when the user moves to an address with a valid ruleset', async () => {
        const { wrapper, router } = await open('/items?ruleset=nowhere')
        expect(wrapper.text()).toContain('not available here')
        await router.push('/scans?ruleset=pvp')
        await flushPromises()
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('removes the notice when the chosen ruleset is no longer the one it names', async () => {
        const { wrapper, store } = await open('/items?ruleset=nowhere')
        store.setRuleset('normal')
        await flushPromises()
        expect(wrapper.text()).not.toContain('not available here')
    })

    it('carries the ruleset of the address being left, not the stored one, while the list loads', async () => {
        get.mockImplementation(() => new Promise(() => undefined))
        const { router } = await open('/items?ruleset=normal', 'pvp')
        await router.push('/scans')
        await flushPromises()
        expect(router.currentRoute.value.fullPath).toBe('/scans?ruleset=normal')
    })

    it('moves the address along when the stored ruleset changes by another path', async () => {
        const { router, store } = await open('/items?ruleset=pvp&quality=RARE')
        store.setRuleset('normal')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query['ruleset']).toBe('normal')
        })
        await flushPromises()
        expect(store.rulesetKey).toBe('normal')
        expect(itemKeys().at(-1)).toBe('normal')
    })

    it('shows the page, not a loading bar for good, after the store changed behind the address', async () => {
        const { wrapper, store } = await open('/items?ruleset=pvp')
        store.setRuleset('normal')
        await vi.waitFor(() => {
            expect(wrapper.find('.item-filters').exists()).toBe(true)
        })
    })
})
