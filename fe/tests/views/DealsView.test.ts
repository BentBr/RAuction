import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { RulesetDeal } from '@/api/types'

import { rulesetDeal } from '../helpers/fixtures'
import {
    dealCalls as dealCallsOf,
    DEALS,
    dealsBody,
    lastDealQuery,
    mountDealsPage,
    respondDeals,
} from '../helpers/dealsPage'
import { pageQuery, switchRuleset } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const respond = (deals: RulesetDeal[], total = deals.length): void => {
    respondDeals(get, deals, total)
}
const dealCalls = () => dealCallsOf(get)
const lastQuery = () => lastDealQuery(get)
const mountDeals = mountDealsPage

describe('DealsView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows the usual price from sales and the suggested price of each deal', async () => {
        respond([rulesetDeal(1, { reference_price: 10000, suggested_price: 8999 })])
        const { wrapper } = await mountDeals()
        const headers = wrapper.findAll('thead th').map((cell) => cell.text())
        const usual = headers.indexOf('Usual price (est. sales)')
        expect(headers[usual + 1]).toBe('Suggested price')
        const cells = wrapper.findAll('tbody tr td').map((cell) => cell.text().replace(/\s+/g, ' '))
        expect(cells[usual]).toBe('1g 0s 0c')
        expect(cells[usual + 1]).toBe('89s 99c')
    })

    it('explains a suggested buy and lists the deals in server order with their figures', async () => {
        respond([
            rulesetDeal(1, { name: 'Thunderfury', quantity: 4, cost: 28000, expected_profit: 9000 }),
            rulesetDeal(2, { name: 'Linen Cloth', faction: 'neutral', house_id: 116, expected_profit: 100 }),
        ])
        const { wrapper } = await mountDeals()
        expect(dealCalls()[0]?.params.path.key).toBe('pvp')
        expect(lastQuery()).toEqual({ page: 1, size: 50 })
        expect(wrapper.text()).toContain('A suggested buy is a listing priced clearly below')
        expect(wrapper.text()).toContain(
            'Expected profit and discount are after the auction house cut (5 % of a sale, 15 % at Blackwater, unless this site is set up otherwise).',
        )
        expect(wrapper.text()).toContain('is not subtracted, because it is returned when the units sell')
        expect(wrapper.text()).toContain('measured from player data, not published by Blizzard')
        const rows = wrapper.findAll('tbody tr')
        expect(rows).toHaveLength(2)
        const first = rows[0]?.text() ?? ''
        expect(first).toContain('Thunderfury')
        expect(first).toContain('Alliance')
        expect(first).toContain('75s 0c')
        expect(first).toContain('2g 80s 0c')
        expect(first).toContain('1g 0s 0c')
        expect(first).toContain('21.1 %')
        expect(first).toContain('40')
        expect(rows[1]?.text()).toContain('Blackwater')
        expect(rows[0]?.find('.deal-profit').exists()).toBe(true)
    })

    it('shows the introduction after the page heading and its lead text', async () => {
        respond([rulesetDeal(1)])
        const { wrapper } = await mountDeals()
        const headings = wrapper.findAll('h1, h2').map((heading) => heading.text())
        expect(headings.slice(0, 2)).toEqual(['Suggested buys', 'Welcome to RAuction'])
        const order = wrapper.get('h1').element.compareDocumentPosition(wrapper.get('.deals-intro').element)
        expect(order & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    })

    it('moves keyboard focus to the page heading when the introduction is dismissed', async () => {
        respond([rulesetDeal(1)])
        const { wrapper } = await mountDeals()
        await wrapper.get('.deals-intro button[aria-label="Dismiss"]').trigger('click')
        await flushPromises()
        expect(wrapper.find('.deals-intro').exists()).toBe(false)
        expect(document.activeElement).toBe(wrapper.get('h1').element)
    })

    it('shows the total cost and expected profit of the page', async () => {
        respond([
            rulesetDeal(1, { cost: 10000, expected_profit: 2000 }),
            rulesetDeal(2, { cost: 5000, expected_profit: 500 }),
        ])
        const { wrapper } = await mountDeals()
        expect(wrapper.get('.deals-total').text()).toBe(
            'This page: cost 1g 50s 0c, expected profit 25s 0c (estimated).',
        )
    })

    it('links an item to its page, with the deal house and the variant when it is not the plain item', async () => {
        respond([rulesetDeal(7, { faction: 'horde' }), rulesetDeal(8, { variant: 'b:5,12742', faction: 'neutral' })])
        const { wrapper } = await mountDeals()
        const links = wrapper.findAll('tbody a').map((link) => link.attributes('href'))
        expect(links).toEqual([
            '/items/7?faction=horde&ruleset=pvp',
            '/items/8?variant=b:5,12742&faction=neutral&ruleset=pvp',
        ])
        expect(wrapper.findAll('tbody tr')[1]?.text()).toContain('b:5,12742')
    })

    it('captions a variant with its readable name and the raw key when it has no label', async () => {
        respond([
            rulesetDeal(8, {
                variant: 'b:5,12742',
                variant_label: { name: 'of the Monkey', stats: ['agility'] },
            }),
            rulesetDeal(9, { variant: 'b:99' }),
        ])
        const { wrapper } = await mountDeals()
        const rows = wrapper.findAll('tbody tr')
        expect(rows[0]?.text()).toContain('of the Monkey (Agility)')
        expect(rows[1]?.text()).toContain('b:99')
    })

    it('labels the sold figure as estimated', async () => {
        respond([rulesetDeal(1)])
        const { wrapper } = await mountDeals()
        expect(wrapper.text()).toContain('Sold/day (estimated)')
    })

    it('says that prices need history when there are no deals, without a table', async () => {
        respond([])
        const { wrapper } = await mountDeals()
        expect(wrapper.text()).toContain('No suggested buys right now. Prices need a few days of history first.')
        expect(wrapper.find('table').exists()).toBe(false)
        expect(wrapper.find('.deals-total').exists()).toBe(false)
    })

    it('shows the error and retries', async () => {
        let failures = 1
        get.mockImplementation((_path: string, options: { params: { query: { size?: number } } }) =>
            options.params.query.size !== 1 && failures-- > 0
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : Promise.resolve({ data: dealsBody([rulesetDeal(1)]) }),
        )
        const { wrapper } = await mountDeals()
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    })

    it('keeps the rows while paging and drops them for another ruleset', async () => {
        respond([rulesetDeal(1)], 120)
        const mounted = await mountDeals()
        const { wrapper } = mounted
        get.mockReturnValue(new Promise(() => {}))
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(dealCalls()).toHaveLength(2)
        })
        expect(lastQuery()).toMatchObject({ page: 2 })
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
        await switchRuleset(mounted, 'normal')
        await vi.waitFor(() => {
            expect(dealCalls().at(-1)?.params.path.key).toBe('normal')
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
    })

    it('shows what the seller receives after the cut next to the suggested price, and the deposit', async () => {
        respond([rulesetDeal(1, { suggested_price: 9500, net_price: 9025, deposit: 240 })])
        const { wrapper } = await mountDeals()
        const headers = wrapper.findAll('thead th').map((cell) => cell.text())
        const suggested = headers.indexOf('Suggested price')
        const deposit = headers.indexOf('Deposit')
        expect(headers[suggested + 1]).toBe('After cut')
        const cells = wrapper.findAll('tbody tr td').map((cell) => cell.text().replace(/\s+/g, ' '))
        expect(cells[suggested + 1]).toBe('90s 25c')
        expect(cells[deposit]).toBe('2s 40c')
    })

    it('shows a dash for the deposit of an item whose vendor price is not known', async () => {
        respond([rulesetDeal(1, { deposit: null })])
        const { wrapper } = await mountDeals()
        const deposit = wrapper.findAll('thead th').findIndex((cell) => cell.text() === 'Deposit')
        expect(wrapper.findAll('tbody tr td')[deposit]?.text()).toBe('—')
    })

    it.each([
        [1234, '12.3 %'],
        [2500, '25 %'],
        [0, '0 %'],
    ])('shows the discount after the cut as the server reports it: %i basis points', async (bps, text) => {
        // A buy price and a usual price that would give 25 % before the cut.
        respond([rulesetDeal(1, { buy_up_to: 7500, reference_price: 10000, discount_bps: bps })])
        const { wrapper } = await mountDeals()
        const discount = wrapper.findAll('thead th').findIndex((cell) => cell.text() === 'Discount')
        expect(wrapper.findAll('tbody tr td')[discount]?.text()).toBe(text)
    })

    it('says at the minimum discount that it is measured after the cut', async () => {
        respond([])
        const { wrapper } = await mountDeals()
        expect(wrapper.text()).toContain('Minimum discount after the cut (%)')
        expect(wrapper.text()).toContain('below the usual price after the auction house cut')
    })

    it('says there are no rows on this page, not that there are no deals, for a page past the end', async () => {
        respond([], 120)
        const { wrapper } = await mountDeals('/deals?page=9')
        expect(wrapper.text()).toContain('No rows on this page.')
        expect(wrapper.text()).not.toContain('No suggested buys right now')
    })

    it('does not keep the rows of another faction while the new ones load', async () => {
        respond([rulesetDeal(1)], 120)
        const { wrapper, router } = await mountDeals()
        get.mockReturnValue(new Promise(() => {}))
        await router.replace({ query: { faction: 'horde' } })
        await vi.waitFor(() => {
            expect(lastQuery()).toMatchObject({ faction: 'horde' })
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
    })

    it('writes the page size to the URL and starts at the first page', async () => {
        respond([rulesetDeal(1)], 120)
        const { wrapper, router } = await mountDeals('/deals?page=3')
        wrapper.findComponent({ name: 'VDataTableServer' }).vm.$emit('update:itemsPerPage', 25)
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ size: '25' })
        })
    })
})

describe('DealsView filters', () => {
    beforeEach(() => {
        get.mockReset()
        respond([rulesetDeal(1)], 120)
    })

    it('sends the faction and settings from the URL, percent as basis points', async () => {
        await mountDeals(
            '/deals?faction=horde&min_discount=30&min_sold=5&max_share=15&window_days=7&min_days=3&page=2&size=25',
        )
        expect(lastQuery()).toEqual({
            faction: 'horde',
            min_discount_bps: 3000,
            min_sold_per_day: 5,
            max_share_bps: 1500,
            window_days: 7,
            min_days: 3,
            page: 2,
            size: 25,
        })
    })

    it('sends nothing but paging by default and drops a junk faction', async () => {
        await mountDeals('/deals?faction=elves')
        expect(lastQuery()).toEqual({ page: 1, size: 50 })
    })

    it('chooses a faction or all houses, writes it to the URL and resets the page', async () => {
        const { wrapper, router } = await mountDeals('/deals?page=3')
        const button = (name: string) => wrapper.findAll('.faction-toggle button').find((b) => b.text().includes(name))
        await button('Horde')?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ faction: 'horde' })
        })
        await flushPromises()
        expect(lastQuery()).toMatchObject({ faction: 'horde', page: 1 })
        await button('All')?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({})
        })
    })

    it('tells that the neutral house is open to both factions', async () => {
        const { wrapper } = await mountDeals()
        expect(wrapper.text()).toContain('A Horde or Alliance player can also buy in the neutral Blackwater house.')
    })

    it('opens the settings by default, with the server defaults as placeholders', async () => {
        const { wrapper } = await mountDeals()
        const panel = wrapper.get('.v-expansion-panel')
        expect(panel.classes()).toContain('v-expansion-panel--active')
        const inputs = wrapper.findAll('.deal-settings .v-text-field input')
        expect(inputs.map((input) => input.attributes('placeholder'))).toEqual([
            'Default: 25',
            'Default: 20',
            'No limit',
            'Default: 20',
            'Default: 14',
            'Default: 5',
        ])
    })

    it('keeps the settings open when one is set', async () => {
        const { wrapper } = await mountDeals('/deals?min_days=2')
        expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
    })

    it('writes a typed setting after a pause in typing and clears it when emptied', async () => {
        const { wrapper, router } = await mountDeals('/deals?page=2&min_days=2')
        const input = wrapper.findAll('.deal-settings input')[0]
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        await input?.setValue('3')
        await input?.setValue('30')
        const before = dealCalls().length
        await vi.advanceTimersByTimeAsync(299)
        expect(pageQuery(router)).toEqual({ page: '2', min_days: '2' })
        expect(dealCalls()).toHaveLength(before)
        await vi.advanceTimersByTimeAsync(2)
        expect(pageQuery(router)).toEqual({ min_discount: '30', min_days: '2' })
        await input?.setValue('')
        await vi.advanceTimersByTimeAsync(301)
        expect(pageQuery(router)).toEqual({ min_days: '2' })
        vi.useRealTimers()
        await flushPromises()
        expect(lastQuery()).toMatchObject({ page: 1 })
    })

    it('writes two settings typed within the same pause', async () => {
        const { wrapper, router } = await mountDeals()
        const inputs = wrapper.findAll('.deal-settings input')
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        await inputs[0]?.setValue('30')
        await inputs[1]?.setValue('5')
        await vi.advanceTimersByTimeAsync(301)
        expect(pageQuery(router)).toEqual({ min_discount: '30', min_sold: '5' })
    })

    it('does not leave a rejected character visible when the value did not change', async () => {
        const { wrapper } = await mountDeals('/deals?min_discount=30')
        const input = wrapper.findAll('.deal-settings input')[0]
        await input?.setValue('30x')
        await flushPromises()
        expect((input?.element as HTMLInputElement).value).toBe('30')
    })

    it('treats a URL value longer than the field takes as out of range', async () => {
        const { wrapper } = await mountDeals('/deals?min_sold=12345678')
        expect(wrapper.text()).toContain('Enter a whole number from 0 to 1000000.')
        expect(dealCalls()).toHaveLength(0)
    })

    function rejectWith(param: string | undefined, message = 'rejected by the server'): void {
        get.mockImplementation((path: string) =>
            path === DEALS
                ? Promise.reject(
                      new ApiError(400, {
                          code: 'invalid_parameter',
                          message,
                          ...(param === undefined ? {} : { param }),
                      }),
                  )
                : Promise.resolve({ data: { data: [] } }),
        )
    }

    it('says at the named field that the server rejected a value that is inside the range', async () => {
        rejectWith('min_discount_bps', 'must be between 0 and 10000')
        const { wrapper } = await mountDeals('/deals?min_discount=30')
        expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
        expect(wrapper.text()).toContain('The server rejected this value.')
        expect(wrapper.text()).not.toContain('Enter a whole number from')
        expect(wrapper.text()).not.toContain('10000')
        expect(wrapper.find('.deal-settings__server').exists()).toBe(false)
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('shows the rejection only at the field the server names', async () => {
        rejectWith('window_days')
        const { wrapper } = await mountDeals('/deals?window_days=9&min_discount=30')
        expect(wrapper.findAll('.deal-settings .v-input--error')).toHaveLength(1)
        expect(wrapper.text()).toContain('The server rejected this value.')
    })

    it('shows the range, not the rejection, for a value outside the range', async () => {
        rejectWith('min_discount_bps')
        const { wrapper } = await mountDeals('/deals?min_discount=150')
        expect(wrapper.text()).toContain('Enter a whole number from 0 to 100.')
        expect(wrapper.text()).not.toContain('The server rejected this value.')
    })

    it('falls back to the server text when the named parameter is no setting', async () => {
        rejectWith('page', 'page must be at least 1')
        const { wrapper } = await mountDeals('/deals?page=2')
        expect(wrapper.get('.deal-settings__server').text()).toContain('page must be at least 1')
    })

    it('does not put a rejection without a parameter into the settings panel', async () => {
        rejectWith(undefined)
        const { wrapper } = await mountDeals('/deals?min_days=9')
        expect(wrapper.find('.deal-settings__server').exists()).toBe(false)
        expect(wrapper.text()).toContain('The request was rejected')
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('keeps the settings open and says what to do while a setting is invalid', async () => {
        const { wrapper } = await mountDeals('/deals?min_discount=150')
        expect(wrapper.get('.v-expansion-panel').classes()).toContain('v-expansion-panel--active')
        expect(wrapper.text()).toContain('Fix the settings to see suggested buys.')
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('shows a field error and sends no request while a setting is out of range', async () => {
        const { wrapper } = await mountDeals('/deals?min_discount=150')
        expect(wrapper.text()).toContain('Enter a whole number from 0 to 100.')
        expect(dealCalls()).toHaveLength(0)
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('rejects a minimum of days above the look-back days', async () => {
        const { wrapper } = await mountDeals('/deals?window_days=3&min_days=5')
        expect(wrapper.text()).toContain('must not exceed the look-back days')
        expect(dealCalls()).toHaveLength(0)
    })

    it('resets the settings to the defaults but keeps faction and size', async () => {
        const { wrapper, router } = await mountDeals(
            '/deals?faction=horde&size=25&min_discount=30&window_days=7&page=2',
        )
        const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
        await reset?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ faction: 'horde', size: '25' })
        })
        await flushPromises()
        expect(lastQuery()).not.toHaveProperty('min_discount_bps')
    })

    it('disables the reset button while every setting is at its default', async () => {
        const { wrapper } = await mountDeals()
        const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
        expect(reset?.classes()).toContain('v-btn--disabled')
    })
})
