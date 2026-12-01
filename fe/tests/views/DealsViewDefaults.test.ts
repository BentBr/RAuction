import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { DEAL_DEFAULTS, rulesetDeal } from '../helpers/fixtures'
import { dealCalls, dealsBody, lastDealQuery, mountDealsPage, respondDeals } from '../helpers/dealsPage'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const placeholders = (wrapper: Awaited<ReturnType<typeof mountDealsPage>>['wrapper']): (string | undefined)[] =>
    wrapper.findAll('.deal-settings input').map((input) => input.attributes('placeholder'))

describe('DealsView default values', () => {
    beforeEach(() => {
        get.mockReset()
        respondDeals(get, [rulesetDeal(1)])
    })

    it('says that empty fields use the defaults shown', async () => {
        const { wrapper } = await mountDealsPage()
        expect(wrapper.get('.v-expansion-panel-text').text()).toContain('Empty fields use the defaults shown.')
    })

    it('keeps the placeholder neutral until the first response arrives', async () => {
        get.mockReturnValue(new Promise(() => {}))
        const { wrapper } = await mountDealsPage()
        expect(placeholders(wrapper)).toEqual(['Default', 'Default', 'Default', 'Default', 'Default'])
    })

    it('shows a default that is not a whole percent with one decimal', async () => {
        get.mockResolvedValue({
            data: dealsBody([rulesetDeal(1)], 1, { ...DEAL_DEFAULTS, min_discount_bps: 2550, max_share_bps: 1999 }),
        })
        const { wrapper } = await mountDealsPage()
        expect(placeholders(wrapper).slice(0, 3)).toEqual(['Default: 25.5', 'Default: 20', 'Default: 20'])
    })

    it('keeps the defaults while a changed setting loads its rows', async () => {
        const { wrapper, router } = await mountDealsPage()
        get.mockReturnValue(new Promise(() => {}))
        await router.replace({ query: { ...router.currentRoute.value.query, min_sold: '3' } })
        await flushPromises()
        expect(placeholders(wrapper)[0]).toBe('Default: 25')
    })

    it('rejects minimum days above the default look-back and names the default', async () => {
        const { wrapper, router } = await mountDealsPage()
        const before = dealCalls(get).length
        await router.replace({ query: { ...router.currentRoute.value.query, min_days: '20' } })
        await flushPromises()
        expect(wrapper.text()).toContain('Must not exceed the look-back of 14 days')
        expect(dealCalls(get)).toHaveLength(before)
    })

    it('rejects a look-back below the default minimum days and names the default', async () => {
        const { wrapper, router } = await mountDealsPage()
        const before = dealCalls(get).length
        await router.replace({ query: { ...router.currentRoute.value.query, window_days: '3' } })
        await flushPromises()
        expect(wrapper.text()).toContain('Must not be below the minimum of 5 days with data')
        expect(dealCalls(get)).toHaveLength(before)
    })

    it('still sends a lone days value before the defaults are known, the server judges it', async () => {
        await mountDealsPage('/deals?min_days=20')
        expect(lastDealQuery(get)).toMatchObject({ min_days: 20 })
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
})
