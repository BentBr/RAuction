import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

import { ApiError } from '@/api/errors'
import { useItemTooltip } from '@/api/hooks/itemTooltip'

import { itemTooltip } from '../helpers/fixtures'
import { useComposable } from '../helpers/setup-composable'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const PATH = '/api/v1/items/{item_id}/tooltip'

describe('useItemTooltip', () => {
    beforeEach(() => {
        get.mockReset()
        get.mockResolvedValue({ data: { data: itemTooltip(7, { name: 'Sword' }) } })
    })

    it('asks nothing while disabled and once when enabled', async () => {
        const enabled = ref(false)
        const { result } = await useComposable(() => useItemTooltip(7, enabled))
        await flushPromises()
        expect(get).not.toHaveBeenCalled()
        enabled.value = true
        await flushPromises()
        expect(get).toHaveBeenCalledTimes(1)
        expect(get).toHaveBeenCalledWith(PATH, { params: { path: { item_id: 7 } } })
        expect(result.data.value?.name).toBe('Sword')
    })

    it('keeps the answer fresh for an hour', async () => {
        const { queryClient } = await useComposable(() => useItemTooltip(7))
        await flushPromises()
        const query = queryClient.getQueryCache().find({ queryKey: ['item-tooltip', 7] })
        expect(query?.isStale()).toBe(false)
        expect(query?.observers[0]?.options.staleTime).toBe(3_600_000)
        // Kept as long as it is fresh, so a second hover minutes later asks nothing.
        expect(query?.observers[0]?.options.gcTime).toBe(3_600_000)
    })

    it('lets an error reach the caller', async () => {
        get.mockReset()
        get.mockRejectedValue(new ApiError(404, { code: 'not_found', message: 'unknown item' }))
        const { result } = await useComposable(() => useItemTooltip(9))
        await flushPromises()
        expect(result.error.value?.message).toBe('unknown item')
    })
})
