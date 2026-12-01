import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'

import ItemFilters from '@/components/items/ItemFilters.vue'

import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

describe('a pending value of a field that goes away', () => {
    async function mountFilters() {
        get.mockResolvedValue({ data: { data: [], meta: { page: 1, size: 100, total: 0 } } })
        const shown = ref(true)
        const host = defineComponent({ render: () => (shown.value ? h(ItemFilters) : null) })
        const result = await mountApp(host, { route: '/items' })
        await flushPromises()
        return { ...result, hide: () => (shown.value = false) }
    }

    it('is written when the field goes away on the same page', async () => {
        const { wrapper, router, hide } = await mountFilters()
        await wrapper.get('input[type="search"]').setValue('sword')
        hide()
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ search: 'sword' })
        })
    })

    it('is dropped when the route changes to another item while the value is pending', async () => {
        get.mockResolvedValue({ data: { data: [], meta: { page: 1, size: 100, total: 0 } } })
        const { wrapper, router } = await mountApp(ItemFilters, { route: '/items/1' })
        await flushPromises()
        await router.push('/items/2')
        await router.push('/items/1')
        await flushPromises()
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        try {
            await wrapper.get('input[type="search"]').setValue('sword')
            const pushed = router.push('/items/2')
            await vi.advanceTimersByTimeAsync(450)
            await pushed
            expect(router.currentRoute.value.fullPath).toBe('/items/2')
        } finally {
            vi.useRealTimers()
        }
    })

    it('is dropped when the route changed first, so the page the user went back to keeps its URL', async () => {
        const { wrapper, router, hide } = await mountFilters()
        await wrapper.get('input[type="search"]').setValue('sword')
        await router.push('/deals?min_sold=5')
        hide()
        await flushPromises()
        expect(router.currentRoute.value.fullPath).toBe('/deals?min_sold=5')
    })
})
