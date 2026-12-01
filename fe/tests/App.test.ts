import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import App from '@/App.vue'

import { mountApp } from './helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

describe('App', () => {
    it('renders the shell with the navigation', async () => {
        get.mockResolvedValue({ data: { data: [], meta: { page: 1, size: 100, total: 0 } } })
        const { wrapper } = await mountApp(App, { route: '/deals' })
        await flushPromises()
        expect(wrapper.text()).toContain('rauction')
        expect(wrapper.text()).toContain('Scans')
    })
})
