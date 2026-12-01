import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, ref } from 'vue'

import { ApiError } from '@/api/errors'
import { useItemTooltip } from '@/api/hooks/itemTooltip'

import { itemTooltip } from '../helpers/fixtures'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const PATH = '/api/v1/items/{item_id}/tooltip'

function harness(queryClient: QueryClient, id: number, enabled: ReturnType<typeof ref<boolean>>) {
    const Probe = defineComponent({
        setup() {
            return useItemTooltip(() => id, enabled)
        },
        template: '<p>{{ data?.name ?? "none" }}</p>',
    })
    return mount(Probe, { global: { plugins: [[VueQueryPlugin, { queryClient }]] } })
}

describe('useItemTooltip', () => {
    beforeEach(() => {
        get.mockReset()
        get.mockResolvedValue({ data: { data: itemTooltip(7, { name: 'Sword' }) } })
    })

    it('asks nothing while disabled and once when enabled', async () => {
        const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
        const enabled = ref(false)
        const wrapper = harness(queryClient, 7, enabled)
        await flushPromises()
        expect(get).not.toHaveBeenCalled()
        enabled.value = true
        await flushPromises()
        expect(get).toHaveBeenCalledTimes(1)
        expect(get).toHaveBeenCalledWith(PATH, { params: { path: { item_id: 7 } } })
        expect(wrapper.text()).toBe('Sword')
    })

    it('shares one request between every user of the same item', async () => {
        const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
        harness(queryClient, 7, ref(true))
        harness(queryClient, 7, ref(true))
        await flushPromises()
        harness(queryClient, 7, ref(true))
        await flushPromises()
        expect(get).toHaveBeenCalledTimes(1)
    })

    it('keeps the answer fresh for an hour', async () => {
        const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
        harness(queryClient, 7, ref(true))
        await flushPromises()
        const state = queryClient.getQueryCache().find({ queryKey: ['item-tooltip', 7] })
        expect(state?.isStale()).toBe(false)
        expect(state?.observers[0]?.options.staleTime).toBe(3_600_000)
    })

    it('lets an error reach the caller', async () => {
        get.mockReset()
        get.mockRejectedValue(new ApiError(404, { code: 'not_found', message: 'unknown item' }))
        const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
        const Probe = defineComponent({
            setup() {
                return useItemTooltip(() => 9, true)
            },
            template: '<p>{{ error?.message ?? "ok" }}</p>',
        })
        const wrapper = mount(Probe, { global: { plugins: [[VueQueryPlugin, { queryClient }]] } })
        await flushPromises()
        expect(wrapper.text()).toBe('unknown item')
    })
})
