import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { DEAL_DEFAULTS, rulesetDeal } from '../helpers/fixtures'
import { ApiError } from '@/api/errors'

import { dealCalls, dealsBody, defaultsCalls, lastDealQuery, mountDealsPage, respondDeals } from '../helpers/dealsPage'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const placeholders = (wrapper: Awaited<ReturnType<typeof mountDealsPage>>['wrapper']): (string | undefined)[] =>
    wrapper.findAll('.deal-settings .v-text-field input').map((input) => input.attributes('placeholder'))

describe('DealsView default values', () => {
    beforeEach(() => {
        get.mockReset()
        respondDeals(get, [rulesetDeal(1)])
    })

    it('says that empty fields use the defaults shown', async () => {
        const { wrapper } = await mountDealsPage()
        expect(wrapper.get('.v-expansion-panel-text').text()).toContain('Empty fields use the defaults shown.')
    })

    it('says at the look-back field that the usual price and the sales per day both use those days', async () => {
        const { wrapper } = await mountDealsPage()
        const hint = 'The usual price and the estimated sales per day are both computed over these days.'
        const field = wrapper.findAll('.deal-settings .v-text-field').find((box) => box.text().includes('Look-back'))
        expect(field?.text()).toContain(hint)
        expect(wrapper.text().split(hint)).toHaveLength(2)
        const describedBy = field?.get('input').attributes('aria-describedby') ?? ''
        expect(wrapper.get(`#${describedBy}`).text()).toContain(hint)
    })

    it('keeps the placeholder neutral until the first response arrives', async () => {
        get.mockReturnValue(new Promise(() => {}))
        const { wrapper } = await mountDealsPage()
        expect(placeholders(wrapper)).toEqual(['Default', 'Default', 'No limit', 'Default', 'Default', 'Default'])
    })

    it('shows a default that is not a whole percent with one decimal', async () => {
        get.mockResolvedValue({
            data: dealsBody([rulesetDeal(1)], 1, { ...DEAL_DEFAULTS, min_discount_bps: 2550, max_share_bps: 1999 }),
        })
        const { wrapper } = await mountDealsPage()
        expect(placeholders(wrapper).slice(0, 4)).toEqual(['Default: 25.5', 'Default: 20', 'No limit', 'Default: 20'])
    })

    it('keeps the defaults while a changed setting loads its rows', async () => {
        const { wrapper, router } = await mountDealsPage()
        get.mockReturnValue(new Promise(() => {}))
        await router.replace({ query: { ...router.currentRoute.value.query, min_sold: '3' } })
        await flushPromises()
        expect(placeholders(wrapper)[0]).toBe('Default: 25')
    })

    it('reads the defaults with a one-row request without settings, once', async () => {
        await mountDealsPage()
        expect(defaultsCalls(get)).toHaveLength(1)
        expect(defaultsCalls(get)[0]?.params).toEqual({ path: { key: 'pvp' }, query: { size: 1 } })
    })

    it('shows the defaults although the filtered request is never sent', async () => {
        const { wrapper } = await mountDealsPage('/deals?min_discount=150')
        expect(dealCalls(get)).toHaveLength(0)
        expect(placeholders(wrapper)[0]).toBe('Default: 25')
    })

    it('shows the defaults although the filtered request fails without settings', async () => {
        get.mockImplementation((_path: string, options: { params: { query: { size?: number } } }) =>
            options.params.query.size === 1
                ? Promise.resolve({ data: dealsBody([]) })
                : Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' })),
        )
        const { wrapper } = await mountDealsPage('/deals?min_sold=3')
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(placeholders(wrapper)[1]).toBe('Default: 20')
    })

    it('rejects minimum days above the default look-back and names the default', async () => {
        const { wrapper } = await mountDealsPage('/deals?min_days=20')
        expect(wrapper.text()).toContain('Must not exceed the look-back of 14 days')
        expect(dealCalls(get)).toHaveLength(0)
    })

    it('rejects a look-back below the default minimum days and names the default', async () => {
        const { wrapper } = await mountDealsPage('/deals?window_days=3')
        expect(wrapper.text()).toContain('Must not be below the minimum of 5 days with data')
        expect(dealCalls(get)).toHaveLength(0)
    })

    it('holds a lone days value from a link until the defaults are known, then validates it', async () => {
        let release: (value: unknown) => void = () => {}
        get.mockImplementation(
            (_path: string, options: { params: { query: { size?: number } } }) =>
                new Promise((resolve) => {
                    if (options.params.query.size === 1) release = resolve
                    else resolve({ data: dealsBody([rulesetDeal(1)]) })
                }),
        )
        const { wrapper } = await mountDealsPage('/deals?min_days=20')
        expect(dealCalls(get)).toHaveLength(0)
        expect(wrapper.text()).not.toContain('Fix the settings')
        expect(wrapper.find('.deals-holding').exists()).toBe(true)
        release({ data: dealsBody([]) })
        await flushPromises()
        expect(wrapper.text()).toContain('Must not exceed the look-back of 14 days')
        expect(dealCalls(get)).toHaveLength(0)
    })

    it('sends a lone days value that fits the defaults once they are known', async () => {
        await mountDealsPage('/deals?min_days=3')
        expect(lastDealQuery(get)).toMatchObject({ min_days: 3 })
    })

    it('stops holding when the defaults cannot be read', async () => {
        get.mockImplementation((_path: string, options: { params: { query: { size?: number } } }) =>
            options.params.query.size === 1
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : Promise.resolve({ data: dealsBody([rulesetDeal(1)]) }),
        )
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        try {
            const { wrapper } = await mountDealsPage('/deals?min_days=20')
            expect(dealCalls(get)).toHaveLength(0)
            expect(wrapper.find('.deals-holding').exists()).toBe(true)
            await vi.advanceTimersByTimeAsync(1100)
            await flushPromises()
            expect(defaultsCalls(get)).toHaveLength(2)
            expect(wrapper.find('.deals-holding').exists()).toBe(false)
            expect(lastDealQuery(get)).toMatchObject({ min_days: 20 })
        } finally {
            vi.useRealTimers()
        }
    })

    it('accepts a typed pair that is consistent even when it contradicts a default', async () => {
        await mountDealsPage('/deals?window_days=3&min_days=2')
        expect(lastDealQuery(get)).toMatchObject({ window_days: 3, min_days: 2 })
    })

    it('keeps the explicit and the combined order message when both are typed', async () => {
        const { wrapper } = await mountDealsPage('/deals?window_days=3&min_days=5')
        expect(wrapper.text()).toContain('must not exceed the look-back days')
    })

    it('sends and keeps in the URL a value typed equal to its default', async () => {
        const { router } = await mountDealsPage('/deals?min_discount=25&window_days=14')
        expect(lastDealQuery(get)).toMatchObject({ min_discount_bps: 2500, window_days: 14 })
        expect(pageQuery(router)).toEqual({ min_discount: '25', window_days: '14' })
    })

    it('enables the reset button only when a value is set', async () => {
        const { wrapper } = await mountDealsPage('/deals?min_days=2')
        const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
        expect(reset?.classes()).not.toContain('v-btn--disabled')
    })

    describe('the panel and its summary', () => {
        const toggle = (wrapper: Awaited<ReturnType<typeof mountDealsPage>>['wrapper']) =>
            wrapper.get('.v-expansion-panel-title')

        it('is open by default and shows no summary while open', async () => {
            const { wrapper } = await mountDealsPage()
            expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
            expect(wrapper.find('.deal-summary').exists()).toBe(false)
        })

        it('collapses on a click, sums up the defaults in effect and remembers the state', async () => {
            const { wrapper } = await mountDealsPage()
            await toggle(wrapper).trigger('click')
            await flushPromises()
            expect(wrapper.get('.v-expansion-panel').classes()).not.toContain('v-expansion-panel--active')
            expect(wrapper.get('.deal-summary').text()).toBe(
                'Discount ≥ 25 % · Sold/day ≥ 20 · Share ≤ 20 % · Look-back 14 days · Min. 5 days',
            )
            expect(localStorage.getItem('rauction.dealSettingsCollapsed')).toBe('true')
        })

        it('starts collapsed when it was collapsed before and opens again on a click', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage()
            expect(wrapper.get('.v-expansion-panel').classes()).not.toContain('v-expansion-panel--active')
            await toggle(wrapper).trigger('click')
            await flushPromises()
            expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
            expect(localStorage.getItem('rauction.dealSettingsCollapsed')).toBe('false')
        })

        it('says "1 day" in the summary for a single day', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage('/deals?window_days=1&min_days=1')
            expect(wrapper.get('.deal-summary').text()).toContain('Look-back 1 day · Min. 1 day')
        })

        it('emphasises a value the user set in the summary', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage('/deals?min_discount=30&window_days=7')
            expect(wrapper.get('.deal-summary').text()).toBe(
                'Discount ≥ 30 % · Sold/day ≥ 20 · Share ≤ 20 % · Look-back 7 days · Min. 5 days',
            )
            expect(wrapper.findAll('.deal-summary__set').map((part) => part.text())).toEqual([
                'Discount ≥ 30 %',
                'Look-back 7 days',
            ])
        })

        it('does not store a collapse for a click while a wrong setting keeps it open', async () => {
            const { wrapper } = await mountDealsPage('/deals?min_discount=150')
            await toggle(wrapper).trigger('click')
            await flushPromises()
            expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
            expect(localStorage.getItem('rauction.dealSettingsCollapsed')).toBeNull()
        })

        it('stays open while a setting is wrong even when it was collapsed', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage('/deals?min_discount=150')
            expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
        })
    })
})
