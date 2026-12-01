import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Scan } from '@/api/types'
import { useMarketStore } from '@/stores/market'
import ScansView from '@/views/ScansView.vue'

import { scan } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

function respondWith(scans: Scan[], total = scans.length): void {
    get.mockResolvedValue({ data: { data: scans, meta: { page: 1, size: 50, total } }, response: new Response() })
}

async function mountScans(route = '/scans') {
    const result = await mountApp(ScansView, { route })
    useMarketStore().setHouse(2)
    await flushPromises()
    return result
}

describe('ScansView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('renders one row per scan and requests the selected market', async () => {
        respondWith([scan(1), scan(2, { kind: 'commodities' }), scan(3)])
        const { wrapper } = await mountScans()
        expect(wrapper.findAll('tbody tr')).toHaveLength(3)
        expect(get).toHaveBeenCalledWith('/api/v1/markets/{house_id}/scans', {
            params: { path: { house_id: 2 }, query: { page: 1, size: 50 } },
        })
    })

    it('shows the failed chip and the error text of a failed scan', async () => {
        respondWith([scan(1, { status: 'failed', error: 'source_unavailable', source_modified_at: null })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('Failed')
        expect(wrapper.text()).toContain('Source unreachable')
    })

    it('shows a status it does not know as it is', async () => {
        respondWith([scan(1, { status: 'paused', kind: 'bundles' })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('paused')
        expect(wrapper.text()).toContain('bundles')
    })

    it('shows an error alert when the request fails', async () => {
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        const { wrapper } = await mountScans()
        expect(wrapper.find('[role="alert"]').exists()).toBe(true)
        expect(wrapper.text()).toContain('The service is unavailable')
    })

    it('reads the page and size from the URL', async () => {
        respondWith([scan(1)], 120)
        await mountScans('/scans?page=2&size=25')
        expect(get).toHaveBeenCalledWith('/api/v1/markets/{house_id}/scans', {
            params: { path: { house_id: 2 }, query: { page: 2, size: 25 } },
        })
    })

    it('falls back to the defaults for junk in the URL', async () => {
        respondWith([scan(1)])
        await mountScans('/scans?page=-3&size=999')
        expect(get).toHaveBeenCalledWith('/api/v1/markets/{house_id}/scans', {
            params: { path: { house_id: 2 }, query: { page: 1, size: 50 } },
        })
    })

    it('asks to select a market when none is selected', async () => {
        const { wrapper } = await mountApp(ScansView, { route: '/scans' })
        await flushPromises()
        expect(get).not.toHaveBeenCalled()
        expect(wrapper.text()).toContain('Select a market')
    })
})
