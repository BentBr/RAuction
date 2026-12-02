import { flushPromises } from '@vue/test-utils'
import { VChip, VDataTableServer, VTooltip } from 'vuetify/components'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Scan } from '@/api/types'
import ScansView from '@/views/ScansView.vue'

import { respondByPath } from '../helpers/api'
import { ruleset, rulesetMarket, scan } from '../helpers/fixtures'
import { mountApp, withRuleset, pageQuery, switchRuleset } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const SCANS = '/api/v1/markets/{house_id}/scans'
const pvp = ruleset('pvp', { name: 'PvP' })

function respondWith(scans: Scan[], total = scans.length): void {
    respondByPath(get, { rulesets: [pvp], scans, scansTotal: total })
}

function scanCalls(): unknown[][] {
    return get.mock.calls.filter(([path]) => path === SCANS)
}

function scanParams(house: number, page = 1, size = 50) {
    return { params: { path: { house_id: house }, query: { page, size } } }
}

async function mountScans(route = '/scans') {
    localStorage.setItem('rauction.ruleset', 'pvp')
    const result = await mountApp(ScansView, { route: withRuleset(route, 'pvp') })
    await flushPromises()
    return result
}

describe('ScansView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('renders one row per scan of the default faction house', async () => {
        respondWith([scan(1), scan(2, { kind: 'commodities' }), scan(3)])
        const { wrapper } = await mountScans()
        expect(wrapper.findAll('tbody tr')).toHaveLength(3)
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(110))
    })

    it('shows the failed chip and the error text of a failed scan', async () => {
        respondWith([scan(1, { status: 'failed', error: 'source_unavailable', source_modified_at: null })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('Failed')
        expect(wrapper.text()).toContain('Source unreachable')
    })

    it('shows readable text for every error kind of the contract', async () => {
        respondWith([scan(1, { status: 'rejected', error: 'no_snapshot' })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('No stored snapshot to compare with')
        expect(wrapper.text()).not.toContain('no_snapshot')
    })

    it('lays the log out as cards on narrow screens like the other tables', async () => {
        respondWith([scan(1)])
        const { wrapper } = await mountScans()
        const table = wrapper.findComponent(VDataTableServer)
        expect(table.props('mobileBreakpoint')).toBe('md')
        expect(table.classes()).toContain('card-table')
    })

    it('shows a status it does not know as it is', async () => {
        // A newer server may send values the generated types do not list.
        const status = 'paused' as Scan['status']
        const kind = 'bundles' as Scan['kind']
        respondWith([scan(1, { status, kind })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('paused')
        expect(wrapper.text()).toContain('bundles')
        expect(wrapper.findComponent(VDataTableServer).findComponent(VChip).props('color')).toBe('secondary')
    })

    it('shows an error alert when the scans request fails', async () => {
        respondByPath(get, { rulesets: [pvp] })
        get.mockImplementation((path: string) =>
            path === SCANS
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : Promise.resolve({ data: { data: [pvp], meta: { page: 1, size: 100, total: 1 } } }),
        )
        const { wrapper } = await mountScans()
        expect(wrapper.find('[role="alert"]').exists()).toBe(true)
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(wrapper.text()).not.toContain('No scans stored')
    })

    it('shows the load error, not the select hint, when no ruleset was ever chosen', async () => {
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        const { wrapper } = await mountApp(ScansView, { route: '/scans' })
        await flushPromises()
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(wrapper.text()).not.toContain('Select a ruleset')
    })

    it('shows the rulesets error and retries the rulesets', async () => {
        get.mockRejectedValueOnce(new ApiError(503, { code: 'unavailable', message: 'down' }))
        respondWith([scan(1)])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    })

    it('reads the page and size from the URL', async () => {
        respondWith([scan(1)], 120)
        await mountScans('/scans?page=2&size=25')
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(110, 2, 25))
    })

    it('falls back to the defaults for junk in the URL', async () => {
        respondWith([scan(1)])
        await mountScans('/scans?page=-3&size=999&faction=orcs')
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(110))
    })

    it('explains the status of a scan in text, not only on hover', async () => {
        respondWith([scan(1, { status: 'rejected' })])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('far smaller than the previous one')
    })

    it('says there are no rows on this page, not that no scans are stored, for a page past the end', async () => {
        respondWith([], 120)
        const { wrapper } = await mountScans('/scans?page=9')
        expect(wrapper.text()).toContain('No rows on this page.')
        expect(wrapper.text()).not.toContain('No scans stored')
    })

    it('shows the empty text only when the request worked and there are no scans', async () => {
        respondWith([])
        const { wrapper } = await mountScans()
        expect(wrapper.text()).toContain('No scans stored')
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('retries the scans from the error alert', async () => {
        let failures = 1
        get.mockImplementation((path: string) => {
            if (path === SCANS && failures-- > 0) {
                return Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
            }
            if (path === SCANS) {
                return Promise.resolve({ data: { data: [scan(1), scan(2)], meta: { page: 1, size: 50, total: 2 } } })
            }
            return Promise.resolve({ data: { data: [pvp], meta: { page: 1, size: 100, total: 1 } } })
        })
        const { wrapper } = await mountScans()
        expect(wrapper.find('[role="alert"]').exists()).toBe(true)
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(scanCalls()).toHaveLength(2)
        expect(wrapper.findAll('tbody tr')).toHaveLength(2)
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    })

    it('keeps the rows and warns when a refetch fails', async () => {
        respondWith([scan(1), scan(2)], 120)
        const { wrapper, queryClient } = await mountScans()
        get.mockRejectedValue(new ApiError(503, { code: 'unavailable', message: 'down' }))
        await queryClient.invalidateQueries({ queryKey: ['scans'] })
        await vi.waitFor(() => {
            expect(wrapper.text()).toContain('Could not refresh. Showing the last loaded data.')
        })
        expect(wrapper.findAll('tbody tr')).toHaveLength(2)
    })

    it('writes the page to the URL and fetches it', async () => {
        respondWith([scan(1)], 120)
        const { wrapper, router } = await mountScans()
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ page: '2' })
        })
        await flushPromises()
        expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(110, 2))
    })

    it('writes the page size to the URL, starts at page 1 and fetches', async () => {
        respondWith([scan(1)], 120)
        const { wrapper, router } = await mountScans('/scans?page=3')
        wrapper.findComponent(VDataTableServer).vm.$emit('update:itemsPerPage', 25)
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ size: '25' })
        })
        await flushPromises()
        expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(110, 1, 25))
    })

    it('keeps the rows on screen while paging', async () => {
        respondWith([scan(1), scan(2)], 120)
        const { wrapper } = await mountScans()
        get.mockReturnValue(new Promise(() => {}))
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(scanCalls()).toHaveLength(2)
        })
        expect(wrapper.findAll('tbody tr')).toHaveLength(2)
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('asks to select a ruleset when the stored one is not listed', async () => {
        respondWith([scan(1)])
        localStorage.setItem('rauction.ruleset', 'gone')
        const { wrapper } = await mountApp(ScansView, { route: withRuleset('/scans', 'gone') })
        await flushPromises()
        expect(scanCalls()).toHaveLength(0)
        expect(wrapper.text()).toContain('Select a ruleset')
    })
})

describe('ScansView faction toggle', () => {
    beforeEach(() => {
        get.mockReset()
    })

    function buttons(wrapper: Awaited<ReturnType<typeof mountScans>>['wrapper']) {
        return wrapper.findAll('.faction-toggle button')
    }

    it('offers the three factions with the default pressed', async () => {
        respondWith([scan(1)])
        const { wrapper } = await mountScans()
        const toggle = buttons(wrapper)
        expect(toggle.map((button) => button.text())).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(toggle.map((button) => button.classes().includes('v-btn--active'))).toEqual([true, false, false])
    })

    it('defaults to the first faction whose house has listings', async () => {
        const markets = [
            rulesetMarket('alliance', { empty: true }),
            rulesetMarket('horde', { houseId: 113 }),
            rulesetMarket('neutral', { houseId: 116 }),
        ]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        await mountScans()
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(113))
    })

    it('lists the scans of the faction in the URL', async () => {
        respondWith([scan(1)])
        await mountScans('/scans?faction=neutral')
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(116))
    })

    it('writes the chosen faction to the URL, resets the page and fetches that house', async () => {
        respondWith([scan(1)], 120)
        const { wrapper, router } = await mountScans('/scans?page=2')
        await buttons(wrapper)[1]?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ faction: 'horde' })
        })
        await flushPromises()
        expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(113))
    })

    it('writes the faction to the URL also when it is the default', async () => {
        respondWith([scan(1)])
        const { wrapper, router } = await mountScans('/scans?faction=horde')
        await buttons(wrapper)[0]?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ faction: 'alliance' })
        })
    })

    it('marks a faction whose house is not stored as unavailable and ignores it in the URL', async () => {
        const markets = [rulesetMarket('alliance'), rulesetMarket('neutral')]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        const { wrapper } = await mountScans('/scans?faction=horde')
        expect(buttons(wrapper).map((button) => button.attributes('aria-disabled'))).toEqual([
            undefined,
            'true',
            undefined,
        ])
        expect(get).toHaveBeenCalledWith(SCANS, scanParams(110))
    })

    it('keeps an unavailable faction focusable and does nothing when it is chosen', async () => {
        const markets = [rulesetMarket('alliance'), rulesetMarket('neutral')]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        const { wrapper, router } = await mountScans()
        const horde = buttons(wrapper)[1]
        expect(horde?.attributes('disabled')).toBeUndefined()
        expect(horde?.attributes('tabindex')).not.toBe('-1')
        await horde?.trigger('click')
        await flushPromises()
        expect(pageQuery(router)).toEqual({})
        expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(110))
    })

    it('shows the explanation of an unavailable house when its button gets keyboard focus', async () => {
        const markets = [rulesetMarket('alliance'), rulesetMarket('neutral')]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        const { wrapper } = await mountScans()
        await buttons(wrapper)[1]?.trigger('focus')
        await vi.waitFor(() => {
            expect(document.body.textContent).toContain('No auction house data for this faction yet.')
            expect(document.querySelector('.v-tooltip .v-overlay__content')).not.toBeNull()
        })
    })

    it('says in visible text, not only in a tooltip, which house has no data', async () => {
        const markets = [rulesetMarket('alliance'), rulesetMarket('neutral')]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        const { wrapper } = await mountScans()
        expect(wrapper.get('.faction-toggle__note').text()).toBe('No auction house data yet for: Horde.')
    })

    it('shows no such note when every house has data', async () => {
        respondWith([scan(1)])
        const { wrapper } = await mountScans()
        expect(wrapper.find('.faction-toggle__note').exists()).toBe(false)
    })

    it('names the cities on every house button and says why a missing house is disabled', async () => {
        const markets = [rulesetMarket('alliance'), rulesetMarket('neutral')]
        respondByPath(get, { rulesets: [ruleset('pvp', { markets })], scans: [scan(1)] })
        const { wrapper } = await mountScans()
        expect(buttons(wrapper).map((button) => button.attributes('aria-label'))).toEqual([
            'Alliance: Stormwind, Ironforge, Darnassus',
            'Horde: No auction house data for this faction yet.',
            'Blackwater: Booty Bay, Gadgetzan, Everlook',
        ])
        const tooltips = wrapper.findAllComponents(VTooltip).map((tooltip) => tooltip.props('text'))
        expect(tooltips).toEqual([
            'Stormwind, Ironforge, Darnassus',
            'No auction house data for this faction yet.',
            'Booty Bay, Gadgetzan, Everlook',
        ])
    })

    it('does not show the rows of the previous faction when switching during a page request', async () => {
        respondWith([scan(1), scan(2)], 120)
        const { wrapper } = await mountScans()
        get.mockReturnValue(new Promise(() => {}))
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(scanCalls()).toHaveLength(2)
        })
        expect(wrapper.findAll('tbody tr')).toHaveLength(2)
        await buttons(wrapper)[1]?.trigger('click')
        await vi.waitFor(() => {
            expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(113))
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
    })

    it('does not show the rows of the previous faction after switching', async () => {
        respondWith([scan(1), scan(2), scan(3)])
        const { wrapper } = await mountScans()
        expect(wrapper.findAll('tbody tr')).toHaveLength(3)
        let release: (value: unknown) => void = () => {}
        get.mockReturnValue(new Promise((resolve) => (release = resolve)))
        await buttons(wrapper)[1]?.trigger('click')
        await vi.waitFor(() => {
            expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(113))
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
        release({ data: { data: [scan(9)], meta: { page: 1, size: 50, total: 1 } } })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    })

    it('follows the selected ruleset', async () => {
        const normal = ruleset('normal', {
            markets: [
                rulesetMarket('alliance', { houseId: 111 }),
                rulesetMarket('horde', { houseId: 114 }),
                rulesetMarket('neutral', { houseId: 117 }),
            ],
        })
        respondByPath(get, { rulesets: [pvp, normal], scans: [scan(1)] })
        const mounted = await mountScans()
        await switchRuleset(mounted, 'normal')
        await flushPromises()
        expect(get).toHaveBeenLastCalledWith(SCANS, scanParams(111))
    })
})
