import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Component } from 'vue'

import { ApiError } from '@/api/errors'
import type { Ruleset } from '@/api/types'
import DealsView from '@/views/DealsView.vue'
import ItemsView from '@/views/ItemsView.vue'
import ItemView from '@/views/ItemView.vue'
import ScansView from '@/views/ScansView.vue'

import { ruleset, rulesetMarket } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const views: [string, Component, string][] = [
    ['DealsView', DealsView, '/deals'],
    ['ItemsView', ItemsView, '/items'],
    ['ItemView', ItemView, '/items/42'],
    ['ScansView', ScansView, '/scans'],
]

function rulesetList(list: Ruleset[]) {
    return Promise.resolve({ data: { data: list, meta: { page: 1, size: 100, total: list.length } } })
}

/** Calls for a ruleset's or a house's data, which need a selected ruleset. */
function dataCalls(): unknown[][] {
    return get.mock.calls.filter(([path]) => typeof path === 'string' && /\{(key|house_id)\}/.test(path))
}

describe.each(views)('%s without a selected ruleset', (_name, view, route) => {
    beforeEach(() => {
        get.mockReset()
        localStorage.clear()
    })

    it('shows loading while the ruleset list loads', async () => {
        get.mockReturnValue(new Promise(() => undefined))
        const { wrapper } = await mountApp(view, { route })
        await flushPromises()
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
        expect(wrapper.text()).not.toContain('Select a ruleset')
        expect(wrapper.text()).not.toContain('No ruleset has data yet')
    })

    it('shows the load error with a retry that loads the list again', async () => {
        get.mockImplementation((path: string) =>
            path === '/api/v1/rulesets'
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : new Promise(() => undefined),
        )
        const { wrapper } = await mountApp(view, { route })
        await flushPromises()
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(wrapper.text()).not.toContain('Select a ruleset')
        get.mockImplementation(() => rulesetList([ruleset('pvp')]))
        const before = get.mock.calls.filter(([path]) => path === '/api/v1/rulesets').length
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(get.mock.calls.filter(([path]) => path === '/api/v1/rulesets')).toHaveLength(before + 1)
        expect(wrapper.text()).toContain('Select a ruleset to continue.')
    })

    it('says that no ruleset has data yet when none can be selected', async () => {
        const empty = ruleset('pvp', { markets: [rulesetMarket('alliance', { empty: true })] })
        get.mockImplementation(() => rulesetList([empty]))
        const { wrapper } = await mountApp(view, { route })
        await flushPromises()
        expect(wrapper.text()).toContain('No ruleset has data yet. The scanner fills this in after its first run.')
        expect(wrapper.text()).not.toContain('Select a ruleset')
        expect(dataCalls()).toHaveLength(0)
    })

    it('asks to select a ruleset when some can be selected', async () => {
        get.mockImplementation(() => rulesetList([ruleset('pvp')]))
        const { wrapper } = await mountApp(view, { route })
        await flushPromises()
        expect(wrapper.text()).toContain('Select a ruleset to continue.')
        expect(dataCalls()).toHaveLength(0)
    })
})
