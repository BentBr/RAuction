import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Listing } from '@/api/types'
import { pageQuery } from '../helpers/mount'
import { factionDetail, historyPoint, listing, rulesetItemDetail, salesPoint, variant } from '../helpers/fixtures'
import {
    ALLIANCE,
    chartData,
    HISTORY,
    HORDE,
    ITEM,
    itemPage,
    LISTINGS,
    NEUTRAL,
    SALES,
    THREE,
} from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)

describe('ItemView price history', () => {
    const days = (price: number) => [
        historyPoint('2026-11-29T00:00:00Z', price),
        historyPoint('2026-11-30T00:00:00Z', price + 100),
    ]

    beforeEach(() => {
        get.mockReset()
    })

    it('draws one price line per faction from the three houses and defaults to a week', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: days(1000), [HORDE]: days(2000), [NEUTRAL]: days(3000) },
        })
        const { wrapper } = await mountItem()
        expect(callsTo(HISTORY).map((call) => call.params.query['range'])).toEqual(['week', 'week', 'week'])
        expect(callsTo(SALES).map((call) => call.params.query['range'])).toEqual(['week', 'week', 'week'])
        const data = chartData(wrapper, 'price')
        expect(data.datasets.map((set) => set.label)).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(data.datasets.map((set) => set.data)).toEqual([
            [1000, 1100],
            [2000, 2100],
            [3000, 3100],
        ])
    })

    it('switches the lines to the median price', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem()
        const buttons = wrapper.findAll('button').filter((button) => button.text() === 'Median price')
        await buttons[0]?.trigger('click')
        await flushPromises()
        expect(chartData(wrapper, 'price').datasets[0]?.data).toEqual([1050, 1150])
    })

    it('writes the range to the URL and requests it', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper, router } = await mountItem()
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ range: 'all' })
        })
        await flushPromises()
        expect(callsTo(HISTORY).at(-1)?.params.query).toMatchObject({ range: 'all' })
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Week')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({})
        })
    })

    it('keeps the median choice in the URL, with the lowest price as the absent default', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper, router } = await mountItem()
        const choose = async (text: string) =>
            wrapper
                .findAll('button')
                .find((button) => button.text() === text)
                ?.trigger('click')
        await choose('Median price')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ metric: 'median' })
        })
        await choose('Lowest price')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({})
        })
    })

    it('opens on the median from the URL and ignores a junk metric', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const median = await mountItem('/items/42?metric=median')
        expect(chartData(median.wrapper, 'price').datasets[0]?.data).toEqual([1050, 1150])
        const junk = await mountItem('/items/42?metric=mean')
        expect(chartData(junk.wrapper, 'price').datasets[0]?.data).toEqual([1000, 1100])
    })

    it('keeps the previous chart, dimmed with a progress bar, while another range loads', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: days(1000) },
            sales: { [ALLIANCE]: [salesPoint('2026-11-30T00:00:00Z', 4)] },
        })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.history-charts--busy').exists()).toBe(false)
        get.mockReturnValue(new Promise(() => undefined))
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(wrapper.find('.history-charts--busy').exists()).toBe(true)
        })
        expect(wrapper.findAll('.history-charts--busy')).toHaveLength(2)
        expect(wrapper.find('.history-charts').attributes('aria-busy')).toBe('true')
        expect(chartData(wrapper, 'price').datasets[0]?.data).toEqual([1000, 1100])
        expect(chartData(wrapper, 'sold').datasets[0]?.data).toEqual([null, 4])
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('keeps the axis format of the points on screen while another range loads', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem('/items/42?range=week')
        const labels = () =>
            (JSON.parse(wrapper.get('.chart-line').attributes('data-chart') ?? '{}') as { labels: string[] }).labels
        const TIME_OF_DAY = /\d{1,2}:\d{2}/
        expect(labels().every((label) => TIME_OF_DAY.test(label))).toBe(true)
        get.mockReturnValue(new Promise(() => undefined))
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(wrapper.find('.history-charts--busy').exists()).toBe(true)
        })
        expect(labels().every((label) => TIME_OF_DAY.test(label))).toBe(true)
    })

    it('draws only the points of the new range once its first answer is there, never both ranges', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000), [HORDE]: days(2000) } })
        const { wrapper } = await mountItem('/items/42?range=week')
        const answer = get.getMockImplementation()
        get.mockImplementation(
            (path: string, options: { params: { path: { house_id?: number }; query: { range?: string } } }) =>
                path === HISTORY && options.params.query.range === 'all' && options.params.path.house_id === HORDE
                    ? new Promise(() => undefined)
                    : answer?.(path, options),
        )
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await flushPromises()
        const chart = chartData(wrapper, 'price')
        expect(chart.labels.some((label) => /\d{1,2}:\d{2}/.test(label))).toBe(false)
        // The Horde still holds its week: it waits, it is not drawn among the daily points.
        expect(chart.datasets.map((set) => set.data)).toEqual([
            [1000, 1100],
            [null, null],
            [null, null],
        ])
        expect(wrapper.find('.price-history .history-charts--busy').exists()).toBe(true)
    })

    it('switches to the date-only axis once the points of a daily range have arrived', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem('/items/42?range=week')
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await flushPromises()
        const labels = (JSON.parse(wrapper.get('.chart-line').attributes('data-chart') ?? '{}') as { labels: string[] })
            .labels
        expect(labels.some((label) => /\d{1,2}:\d{2}/.test(label))).toBe(false)
    })

    it.each(['year', 'month', 'quarter'])('falls back to a week for the range %s without an error', async (range) => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem(`/items/42?range=${range}`)
        expect(callsTo(HISTORY).map((call) => call.params.query['range'])).toEqual(['week', 'week', 'week'])
        expect(callsTo(SALES).map((call) => call.params.query['range'])).toEqual(['week', 'week', 'week'])
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
        expect(wrapper.get('[aria-label="Time range"] .v-btn--active').text()).toBe('Week')
        expect(chartData(wrapper, 'price').datasets[0]?.data).toEqual([1000, 1100])
    })

    it('offers the ranges day, week and all', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.findAll('[aria-label="Time range"] button').map((button) => button.text())).toEqual([
            'Day',
            'Week',
            'All',
        ])
    })

    it('gives the chart a text alternative with the lowest and the latest price', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: [...days(1000), historyPoint('2026-12-01T00:00:00Z', 500)] },
        })
        const { wrapper } = await mountItem()
        const table = wrapper.get('div.visually-hidden table')
        expect(table.text()).toContain('Lowest and latest value of the lowest price in the range, per faction')
        expect(table.findAll('tbody tr')[0]?.text()).toBe('Alliance5s 0c5s 0c')
        expect(table.findAll('tbody tr')[1]?.text()).toContain('No prices')
        expect(wrapper.get('.history-chart').attributes('aria-hidden')).toBe('true')
        // Only a wrapper can be clipped away; a clipped table would still widen the page.
        expect(table.classes()).not.toContain('visually-hidden')
    })

    it('leaves factions without a point out of the tooltip', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem()
        const line = wrapper.findComponent({ name: 'line-stub' })
        const options = line.props('options') as {
            plugins: { tooltip: { filter: (item: { parsed: { y: number | null } }) => boolean } }
        }
        expect(options.plugins.tooltip.filter({ parsed: { y: 5 } })).toBe(true)
        expect(options.plugins.tooltip.filter({ parsed: { y: null } })).toBe(false)
    })

    it('draws no empty charts and no empty text while the first load runs', async () => {
        get.mockImplementation((path: string) =>
            path === ITEM ? Promise.resolve({ data: { data: THREE } }) : new Promise(() => {}),
        )
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
        expect(wrapper.text()).not.toContain('No price history')
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('names the metric shown in the text alternative', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000) } })
        const { wrapper } = await mountItem()
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Median price')
            ?.trigger('click')
        await flushPromises()
        const table = wrapper.get('div.visually-hidden table')
        expect(table.text()).toContain('median price')
        expect(table.findAll('tbody tr')[0]?.text()).toBe('Alliance10s 50c11s 50c')
    })

    it('says so when there is no history', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('No price history for this variant in the range yet.')
        expect(wrapper.find('.chart-line').exists()).toBe(false)
    })

    it('keeps the other factions when one history fails, and retries it', async () => {
        respond({
            item: THREE,
            history: {
                [ALLIANCE]: new ApiError(503, { code: 'unavailable', message: 'down' }),
                [HORDE]: days(2000),
            },
        })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(wrapper.get('.price-history').text()).toContain('The price history could not be loaded.')
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(false)
        expect(chartData(wrapper, 'price').datasets[1]?.data).toEqual([2000, 2100])
        const before = callsTo(HISTORY).length
        const retry = wrapper.findAll('[role="alert"] button').find((button) => button.text() === 'Retry')
        await retry?.trigger('click')
        await flushPromises()
        expect(callsTo(HISTORY).length).toBe(before + 1)
    })
})

describe('ItemView listings', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('lists the listings of the cheapest faction first', async () => {
        respond({
            item: THREE,
            listings: {
                [HORDE]: [
                    listing(90000, { quantity: 3, time_left: 'SHORT' }),
                    listing(95000, { bid: 80000, time_left: 'VERY_LONG' }),
                ],
            },
        })
        const { wrapper } = await mountItem()
        expect(callsTo(LISTINGS)).toHaveLength(1)
        expect(callsTo(LISTINGS)[0]?.params).toEqual({
            path: { house_id: HORDE, item_id: 42 },
            query: { variant: '', page: 1, size: 50 },
        })
        const rows = wrapper.findAll('section[aria-label="Current listings"] tbody tr')
        expect(rows).toHaveLength(2)
        expect(rows[0]?.text()).toContain('9g 0s 0c')
        expect(rows[0]?.text()).toContain('Under 30 min')
        expect(rows[0]?.text()).toContain('—')
        expect(rows[1]?.text()).toContain('8g 0s 0c')
        expect(rows[1]?.text()).toContain('Over 12 h')
    })

    it('shows no listings of the previous variant while the new variant loads', async () => {
        const item = rulesetItemDetail(42, {
            horde: factionDetail(700, [variant('', 700), variant('b:5', 900)], { house_id: HORDE }),
        })
        respond({ item, listings: { [HORDE]: [listing(1), listing(2)] }, listingsTotal: 120 })
        const { wrapper, router } = await mountItem()
        get.mockImplementation((path: string) =>
            path === LISTINGS ? new Promise(() => {}) : Promise.reject(new Error('unexpected')),
        )
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(callsTo(LISTINGS)).toHaveLength(2)
        })
        expect(wrapper.findAll('section[aria-label="Current listings"] tbody tr')).toHaveLength(2)
        await router.replace({ query: { variant: 'b:5' } })
        await vi.waitFor(() => {
            expect(callsTo(LISTINGS).at(-1)?.params.query).toMatchObject({ variant: 'b:5' })
        })
        await flushPromises()
        expect(wrapper.findAll('section[aria-label="Current listings"] tbody tr')).toHaveLength(0)
    })

    it('opens on the faction that lists the chosen variant, not on the item-level cheapest', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(100, [variant('', 100)]),
            horde: factionDetail(900, [variant('', null), variant('b:5', 900)], { house_id: HORDE }),
        })
        respond({ item, listings: { [HORDE]: [listing(900)], [ALLIANCE]: [listing(100)] } })
        await mountItem('/items/42?variant=b%3A5')
        expect(callsTo(LISTINGS)).toHaveLength(1)
        expect(callsTo(LISTINGS)[0]?.params.path['house_id']).toBe(HORDE)
    })

    it('shows an unknown time left as it is', async () => {
        // A newer server may send a value the generated type does not list.
        const unknown = 'FOREVER' as Listing['time_left']
        respond({ item: THREE, listings: { [HORDE]: [listing(100, { time_left: unknown })] } })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('FOREVER')
    })

    it('switches the listings to another faction through the URL', async () => {
        respond({ item: THREE, listings: { [HORDE]: [listing(1)], [ALLIANCE]: [listing(2), listing(3)] } })
        const { wrapper, router } = await mountItem()
        await wrapper.get('section[aria-label="Current listings"] .faction-toggle button').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ faction: 'alliance' })
        })
        await flushPromises()
        expect(callsTo(LISTINGS).at(-1)?.params.path['house_id']).toBe(ALLIANCE)
        expect(wrapper.findAll('section[aria-label="Current listings"] tbody tr')).toHaveLength(2)
    })

    it('marks a faction without a house as unavailable', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(null, [variant('', null)], { house_id: null }),
            horde: factionDetail(5000, undefined, { house_id: HORDE }),
        })
        respond({ item })
        const { wrapper } = await mountItem()
        const buttons = wrapper.findAll('section[aria-label="Current listings"] .faction-toggle button')
        expect(buttons[0]?.attributes('aria-disabled')).toBe('true')
        expect(buttons[0]?.attributes('disabled')).toBeUndefined()
    })

    it('pages the listings through the URL', async () => {
        respond({ item: THREE, listings: { [HORDE]: [listing(1)] }, listingsTotal: 120 })
        const { wrapper, router } = await mountItem()
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ page: '2' })
        })
        await flushPromises()
        expect(callsTo(LISTINGS).at(-1)?.params.query).toMatchObject({ page: 2 })
    })

    it('says when the house has no listing of the variant', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('No active listings of this variant in this auction house.')
    })

    it('says there are no rows on this page for a page past the end', async () => {
        respond({ item: THREE, listings: { [HORDE]: [] }, listingsTotal: 120 })
        const { wrapper } = await mountItem('/items/42?page=9')
        expect(wrapper.text()).toContain('No rows on this page.')
        expect(wrapper.text()).not.toContain('No active listings')
    })

    it('shows a listings error with a retry', async () => {
        respond({ item: THREE, listings: { [HORDE]: new ApiError(503, { code: 'unavailable', message: 'down' }) } })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('The service is unavailable')
    })

    it('waits for no listings when the item is listed nowhere and has no house', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(null, [variant('', null)], { house_id: null }),
            horde: factionDetail(null, [variant('', null)], { house_id: null }),
            neutral: factionDetail(null, [variant('', null)], { house_id: null }),
        })
        respond({ item })
        await mountItem()
        expect(callsTo(LISTINGS)).toHaveLength(0)
        expect(callsTo(HISTORY)).toHaveLength(0)
        expect(callsTo(SALES)).toHaveLength(0)
    })
})
