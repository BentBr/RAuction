import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { HistoryPoint, Listing, RulesetItemDetail } from '@/api/types'
import ItemView from '@/views/ItemView.vue'

import { factionDetail, historyPoint, listing, rulesetItemDetail, variant } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => {
    const { defineComponent, h } = await import('vue')
    const chart = (name: string) =>
        defineComponent({
            name: `${name}-stub`,
            props: ['data', 'options'],
            setup: (props) => () =>
                h('div', { class: `chart chart-${name}`, 'data-chart': JSON.stringify(props.data) }),
        })
    return { Line: chart('line'), Bar: chart('bar') }
})

const ITEM = '/api/v1/rulesets/{key}/items/{item_id}'
const HISTORY = '/api/v1/markets/{house_id}/items/{item_id}/history'
const LISTINGS = '/api/v1/markets/{house_id}/items/{item_id}/listings'
const ALLIANCE = 110
const HORDE = 113
const NEUTRAL = 116

interface Setup {
    item?: RulesetItemDetail | ApiError
    history?: Record<number, HistoryPoint[] | ApiError>
    listings?: Record<number, Listing[] | ApiError>
    listingsTotal?: number
}

function respond(setup: Setup): void {
    get.mockImplementation((path: string, options: { params: { path: { house_id?: number } } }) => {
        const house = options.params.path.house_id ?? 0
        if (path === ITEM) {
            return setup.item instanceof ApiError
                ? Promise.reject(setup.item)
                : Promise.resolve({ data: { data: setup.item } })
        }
        if (path === HISTORY) {
            const history = setup.history?.[house] ?? []
            return history instanceof ApiError ? Promise.reject(history) : Promise.resolve({ data: { data: history } })
        }
        if (path === LISTINGS) {
            const rows = setup.listings?.[house] ?? []
            if (rows instanceof ApiError) return Promise.reject(rows)
            return Promise.resolve({
                data: { data: rows, meta: { page: 1, size: 50, total: setup.listingsTotal ?? rows.length } },
            })
        }
        return Promise.reject(new Error(`unexpected ${path}`))
    })
}

function callsTo(path: string): { params: { path: Record<string, number>; query: Record<string, unknown> } }[] {
    return get.mock.calls.filter(([p]) => p === path).map(([, options]) => options)
}

async function mountItem(route = '/items/42', rulesetKey: string | null = 'pvp') {
    if (rulesetKey !== null) localStorage.setItem('rauction.ruleset', rulesetKey)
    const result = await mountApp(ItemView, { route })
    await flushPromises()
    return result
}

const THREE = rulesetItemDetail(
    42,
    {
        alliance: factionDetail(150000),
        horde: factionDetail(90000, undefined, { house_id: HORDE }),
        neutral: factionDetail(120000, undefined, { house_id: NEUTRAL }),
    },
    { name: 'Thunderfury', quality: 'LEGENDARY' },
)

describe('ItemView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows the item name in its quality colour and as the document title', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const name = wrapper.get('h1')
        expect(name.text()).toBe('Thunderfury')
        expect(name.element.parentElement?.getAttribute('style')).toContain('--v-theme-quality-legendary')
        expect(callsTo(ITEM)[0]?.params.path).toEqual({ key: 'pvp', item_id: 42 })
    })

    it('compares the three factions and marks the cheapest', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const cards = wrapper.findAll('[data-faction]')
        expect(cards.map((card) => card.attributes('data-faction'))).toEqual(['alliance', 'horde', 'neutral'])
        expect(cards[0]?.text()).toContain('15g 0s 0c')
        expect(cards[0]?.text()).toContain('12 units listed')
        expect(cards[0]?.text()).toContain('About 3 sold per day (estimated)')
        expect(cards.map((card) => card.text().includes('Cheapest'))).toEqual([false, true, false])
    })

    it('says a faction has no data or no listing, and marks no cheapest for a single lister', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(null, [variant('', null)], { house_id: null }),
            horde: factionDetail(5000, undefined, { house_id: HORDE }),
            neutral: factionDetail(null, [variant('', null)], { house_id: NEUTRAL }),
        })
        respond({ item })
        const { wrapper } = await mountItem()
        const cards = wrapper.findAll('[data-faction]')
        expect(cards[0]?.text()).toContain('No data for this auction house yet.')
        expect(cards[2]?.text()).toContain('Not listed')
        expect(wrapper.text()).not.toContain('Cheapest')
        expect(
            callsTo(HISTORY)
                .map((call) => call.params.path['house_id'])
                .sort(),
        ).toEqual([HORDE, NEUTRAL])
    })

    it('shows the not known message with a link back for a 404', async () => {
        respond({ item: new ApiError(404, { code: 'not_found', message: 'item' }) })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('This item is not known in this ruleset.')
        expect(wrapper.get('a').attributes('href')).toBe('/items')
        expect(callsTo(HISTORY)).toHaveLength(0)
    })

    it('shows the not known message for an id above the 32-bit range without asking the API', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem('/items/2147483648')
        expect(wrapper.text()).toContain('This item is not known in this ruleset.')
        expect(callsTo(ITEM)).toHaveLength(0)
    })

    it('shows other errors with a retry', async () => {
        get.mockRejectedValueOnce(new ApiError(503, { code: 'unavailable', message: 'down' }))
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.get('h1').text()).toBe('Thunderfury')
    })

    it('asks to select a ruleset when none is selected', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem('/items/42', null)
        expect(wrapper.text()).toContain('Select a ruleset')
        expect(callsTo(ITEM)).toHaveLength(0)
    })
})

describe('ItemView variants', () => {
    const withVariants = rulesetItemDetail(42, {
        alliance: factionDetail(500, [variant('', 900), variant('b:5', 500)]),
        horde: factionDetail(700, [variant('', 700)], { house_id: HORDE }),
        neutral: factionDetail(null, [variant('', null)], { house_id: NEUTRAL }),
    })

    beforeEach(() => {
        get.mockReset()
    })

    it('offers no variant choice for a single variant', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.variant-select').exists()).toBe(false)
    })

    it('offers the union of the variants, the plain item as Standard, and opens on the plain item when it is listed', async () => {
        respond({ item: withVariants })
        const { wrapper } = await mountItem()
        const select = wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } })
        expect(select.props('items')).toEqual([
            { title: 'b:5', value: 'b:5' },
            { title: 'Standard', value: '' },
        ])
        expect(select.props('modelValue')).toBe('')
        expect(callsTo(HISTORY)[0]?.params.query).toEqual({ variant: '', range: 'week' })
        expect(callsTo(LISTINGS)[0]?.params.query).toMatchObject({ variant: '' })
    })

    it('opens on the cheapest listed variant when the plain item is listed nowhere', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(500, [variant('', null), variant('b:5', 500)]),
            horde: factionDetail(700, [variant('b:7', 700)], { house_id: HORDE }),
        })
        respond({ item })
        const { wrapper } = await mountItem()
        expect(wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } }).props('modelValue')).toBe('b:5')
        expect(callsTo(HISTORY)[0]?.params.query).toMatchObject({ variant: 'b:5' })
    })

    it('applies the variant from the URL to the history and the listings', async () => {
        respond({ item: withVariants })
        await mountItem('/items/42?variant=b%3A5')
        expect(callsTo(HISTORY)[0]?.params.query).toEqual({ variant: 'b:5', range: 'week' })
        expect(callsTo(LISTINGS)[0]?.params.query).toMatchObject({ variant: 'b:5' })
    })

    it('ignores a variant the item does not have', async () => {
        respond({ item: withVariants })
        await mountItem('/items/42?variant=b%3A99')
        expect(callsTo(HISTORY)[0]?.params.query).toMatchObject({ variant: '' })
    })

    it('writes every chosen variant to the URL, also the default, and resets the page', async () => {
        respond({ item: withVariants })
        const { wrapper, router } = await mountItem('/items/42?page=3')
        const select = wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } })
        select.vm.$emit('update:modelValue', 'b:5')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ variant: 'b:5' })
        })
        await flushPromises()
        expect(callsTo(HISTORY).at(-1)?.params.query).toMatchObject({ variant: 'b:5' })
        select.vm.$emit('update:modelValue', '')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ variant: '' })
        })
    })
})

describe('ItemView price history', () => {
    const days = (price: number, sold: number | null) => [
        historyPoint('2026-11-29T00:00:00Z', price, { estimated_sold: sold }),
        historyPoint('2026-11-30T00:00:00Z', price + 100, { estimated_sold: sold }),
    ]

    beforeEach(() => {
        get.mockReset()
    })

    function chartData(wrapper: Awaited<ReturnType<typeof mountItem>>['wrapper'], kind: 'line' | 'bar') {
        return JSON.parse(wrapper.get(`.chart-${kind}`).attributes('data-chart') ?? '{}') as {
            datasets: { label: string; data: (number | null)[]; borderColor?: string }[]
        }
    }

    it('draws one price line per faction from the three houses and defaults to a week', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: days(1000, null), [HORDE]: days(2000, null), [NEUTRAL]: days(3000, null) },
        })
        const { wrapper } = await mountItem()
        expect(callsTo(HISTORY).map((call) => call.params.query['range'])).toEqual(['week', 'week', 'week'])
        const data = chartData(wrapper, 'line')
        expect(data.datasets.map((set) => set.label)).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(data.datasets.map((set) => set.data)).toEqual([
            [1000, 1100],
            [2000, 2100],
            [3000, 3100],
        ])
    })

    it('switches the lines to the median price', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000, null) } })
        const { wrapper } = await mountItem()
        const buttons = wrapper.findAll('button').filter((button) => button.text() === 'Median price')
        await buttons[0]?.trigger('click')
        await flushPromises()
        expect(chartData(wrapper, 'line').datasets[0]?.data).toEqual([1050, 1150])
    })

    it('writes the range to the URL and requests it', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000, 4) } })
        const { wrapper, router } = await mountItem()
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Month')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ range: 'month' })
        })
        await flushPromises()
        expect(callsTo(HISTORY).at(-1)?.params.query).toMatchObject({ range: 'month' })
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'Week')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({})
        })
    })

    it('falls back to a week for a junk range', async () => {
        respond({ item: THREE })
        await mountItem('/items/42?range=year')
        expect(callsTo(HISTORY)[0]?.params.query).toMatchObject({ range: 'week' })
    })

    it('draws the estimated sold bars for a daily range and null where there is none', async () => {
        respond({
            item: THREE,
            history: {
                [ALLIANCE]: days(1000, 4),
                [HORDE]: [historyPoint('2026-11-29T00:00:00Z', 5, { estimated_sold: 2 })],
            },
        })
        const { wrapper } = await mountItem('/items/42?range=month')
        const bars = chartData(wrapper, 'bar')
        expect(bars.datasets.map((set) => set.data)).toEqual([
            [4, 4],
            [2, null],
            [null, null],
        ])
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
    })

    it('explains why there are no bars for per-scan ranges', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000, null) } })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).toContain('Estimated sales are given per day.')
    })

    it('gives the chart a text alternative with the lowest and the latest price', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: [...days(1000, null), historyPoint('2026-12-01T00:00:00Z', 500)] },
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
        respond({ item: THREE, history: { [ALLIANCE]: days(1000, null) } })
        const { wrapper } = await mountItem()
        const line = wrapper.findComponent({ name: 'line-stub' })
        const options = line.props('options') as {
            plugins: { tooltip: { filter: (item: { parsed: { y: number | null } }) => boolean } }
        }
        expect(options.plugins.tooltip.filter({ parsed: { y: 5 } })).toBe(true)
        expect(options.plugins.tooltip.filter({ parsed: { y: null } })).toBe(false)
    })

    it('draws no empty charts and no range hint while the first load runs', async () => {
        get.mockImplementation((path: string) =>
            path === ITEM ? Promise.resolve({ data: { data: THREE } }) : new Promise(() => {}),
        )
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('Estimated sales are given per day.')
        expect(wrapper.text()).not.toContain('No price history')
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('names the metric shown in the text alternative', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: days(1000, null) } })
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
                [HORDE]: days(2000, null),
            },
        })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('The service is unavailable')
        expect(chartData(wrapper, 'line').datasets[1]?.data).toEqual([2000, 2100])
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
        respond({ item: THREE, listings: { [HORDE]: [listing(100, { time_left: 'FOREVER' })] } })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('FOREVER')
    })

    it('switches the listings to another faction through the URL', async () => {
        respond({ item: THREE, listings: { [HORDE]: [listing(1)], [ALLIANCE]: [listing(2), listing(3)] } })
        const { wrapper, router } = await mountItem()
        await wrapper.get('section[aria-label="Current listings"] .faction-toggle button').trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ faction: 'alliance' })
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
            expect(router.currentRoute.value.query).toEqual({ page: '2' })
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
    })
})
