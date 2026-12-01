import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Health } from '@/api/types'
import HealthView from '@/views/HealthView.vue'

import { health } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

function respondWith(overrides: Partial<Health> = {}): void {
    get.mockResolvedValue({ data: { data: health(overrides) } })
}

async function mountHealth() {
    const result = await mountApp(HealthView, { route: '/health' })
    await flushPromises()
    return result
}

type Wrapper = Awaited<ReturnType<typeof mountHealth>>['wrapper']

function chip(wrapper: Wrapper, key: string): string {
    return wrapper.get(`[data-chip="${key}"]`).text()
}

describe('HealthView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows an operational service with every chip in order', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        expect(get).toHaveBeenCalledWith('/api/v1/health')
        expect(wrapper.get('.health-status').text()).toBe('All systems operational')
        expect(wrapper.findAll('[data-chip]').map((node) => node.attributes('data-chip'))).toEqual([
            'database',
            'scanner',
            'server',
            'network',
            'version',
            'request',
        ])
        expect(chip(wrapper, 'database')).toContain('1.2 ms')
        expect(chip(wrapper, 'server')).toContain('2.5 ms')
        expect(chip(wrapper, 'network')).toMatch(/Network\s*\d+ ms/)
        expect(chip(wrapper, 'version')).toContain('0.1.0')
    })

    it('shows a degraded service', async () => {
        respondWith({ status: 'degraded' })
        const { wrapper } = await mountHealth()
        expect(wrapper.get('.health-status').text()).toBe('Degraded')
    })

    it('shows the database as down in red', async () => {
        respondWith({ db_ok: false, status: 'degraded' })
        const { wrapper } = await mountHealth()
        expect(chip(wrapper, 'database')).toContain('down')
        expect(wrapper.get('[data-chip="database"] .v-chip').classes()).toContain('text-error')
    })

    it('shows the scanner as alive with its ages as visible text', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        expect(chip(wrapper, 'scanner')).toContain('alive')
        expect(chip(wrapper, 'scanner')).toContain('Last check 42 s ago, last scan 5 min ago.')
    })

    it('shows a stalled scanner and says when there is no data yet', async () => {
        respondWith({ scanner_ok: false, last_check_age_seconds: null, last_scan_age_seconds: null })
        const { wrapper } = await mountHealth()
        expect(chip(wrapper, 'scanner')).toContain('stalled')
        expect(chip(wrapper, 'scanner')).toContain('Last check no data yet ago, last scan no data yet ago.')
        expect(wrapper.get('[data-chip="scanner"] .v-chip').classes()).toContain('text-warning')
    })

    it('truncates the request id and keeps the full value as title', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        expect(chip(wrapper, 'request')).toContain('123e4567-e89b…')
        expect(wrapper.get('[data-chip="request"] .v-chip').attributes('title')).toBe(
            '123e4567-e89b-12d3-a456-426614174000',
        )
    })

    it('keeps a short request id whole', async () => {
        respondWith({ request_id: 'abc' })
        const { wrapper } = await mountHealth()
        expect(chip(wrapper, 'request')).toContain('abc')
        expect(chip(wrapper, 'request')).not.toContain('…')
    })

    it('toggles the raw response, the whole envelope exactly as received', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        const toggle = wrapper.get('button[aria-controls="health-raw"]')
        expect(toggle.text()).toBe('Show raw response')
        expect(toggle.attributes('aria-expanded')).toBe('false')
        expect(wrapper.find('pre').exists()).toBe(false)
        await toggle.trigger('click')
        expect(toggle.text()).toBe('Hide raw response')
        expect(toggle.attributes('aria-expanded')).toBe('true')
        expect(wrapper.get('pre').text()).toBe(JSON.stringify({ data: health() }, null, 2))
        await toggle.trigger('click')
        expect(wrapper.find('pre').exists()).toBe(false)
    })

    it('refreshes on demand', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        const refresh = wrapper.findAll('button').find((button) => button.text() === 'Refresh')
        await refresh?.trigger('click')
        await flushPromises()
        expect(get).toHaveBeenCalledTimes(2)
    })

    it('shows a progress bar while a refresh runs', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        get.mockReturnValue(new Promise(() => {}))
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Refresh')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
        })
        expect(wrapper.find('[data-chip]').exists()).toBe(true)
    })

    it('shows the API as unreachable with the error and a retry', async () => {
        get.mockRejectedValueOnce(new ApiError(503, { code: 'unavailable', message: 'down' }))
        respondWith()
        const { wrapper } = await mountHealth()
        expect(wrapper.get('.health-status').text()).toBe('API unreachable')
        expect(wrapper.get('[role="alert"]').text()).toContain('The service is unavailable')
        expect(wrapper.find('[data-chip]').exists()).toBe(false)
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.get('.health-status').text()).toBe('All systems operational')
    })

    it('keeps the last reading and marks the API unreachable when a refresh fails', async () => {
        respondWith()
        const { wrapper } = await mountHealth()
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Refresh')
            ?.trigger('click')
        await flushPromises()
        expect(wrapper.get('.health-status').text()).toBe('API unreachable')
        expect(wrapper.text()).toContain('Could not refresh. Showing the last loaded data.')
        expect(chip(wrapper, 'database')).toContain('1.2 ms')
    })
})
