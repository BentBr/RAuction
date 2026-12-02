import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import { historyPoint } from '../helpers/fixtures'
import { ALLIANCE, HISTORY, HORDE, ITEM, itemPage, NEUTRAL, THREE } from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)
type Page = Awaited<ReturnType<typeof mountItem>>['wrapper']

const NOW = '2026-12-10T15:00:00Z'
const dayAt = (date: number): string => `2026-12-${String(date).padStart(2, '0')}T00:00:00Z`
/** One daily point per December day from `from` to `to`; the day of the month is its sold figure. */
const daily = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, index) =>
        historyPoint(dayAt(from + index), 1000, { estimated_sold: from + index }),
    )
/** Per-scan points of today, which carry no sold figure. */
const scans = (price: number) => [
    historyPoint('2026-12-10T10:00:00Z', price),
    historyPoint('2026-12-10T11:00:00Z', price + 100),
]

function chartData(wrapper: Page, kind: 'line' | 'bar') {
    return JSON.parse(wrapper.get(`.chart-${kind}`).attributes('data-chart') ?? '{}') as {
        labels: string[]
        datasets: { data: (number | null)[]; backgroundColor?: string[] }[]
    }
}
const bars = (wrapper: Page) => chartData(wrapper, 'bar').datasets.map((set) => set.data)
const soldRows = (wrapper: Page) =>
    wrapper
        .findAll('table')
        .find((table) => table.text().includes('Estimated units sold per day'))
        ?.findAll('tbody th')
        .map((row) => row.text()) ?? []
const rangesOf = (house: number) =>
    callsTo(HISTORY)
        .filter((call) => call.params.path['house_id'] === house)
        .map((call) => call.params.query['range'])
const click = (wrapper: Page, label: string) =>
    wrapper
        .findAll('button')
        .find((button) => button.text() === label)
        ?.trigger('click')

describe('ItemView estimated sales per day', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(NOW) })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('shows the last seven UTC days of the month for a week, today included', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem()
        expect(rangesOf(ALLIANCE)).toEqual(['week', 'month'])
        expect(bars(wrapper)[0]).toEqual([4, 5, 6, 7, 8, 9, 10])
        expect(chartData(wrapper, 'bar').labels).toHaveLength(7)
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
    })

    it('shows yesterday and today so far for a day', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem('/items/42?range=day')
        expect(rangesOf(ALLIANCE)).toEqual(['day', 'month'])
        expect(bars(wrapper)[0]).toEqual([9, 10])
        const rows = soldRows(wrapper)
        expect(rows).toHaveLength(2)
        expect(rows.map((row) => row.includes('today so far'))).toEqual([false, true])
    })

    it('draws the bar of today lighter in a week', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem()
        const fills = chartData(wrapper, 'bar').datasets[0]?.backgroundColor ?? []
        expect(fills).toHaveLength(7)
        expect(new Set(fills.slice(0, 6)).size).toBe(1)
        expect(fills[6]).not.toBe(fills[0])
        expect(soldRows(wrapper).map((row) => row.includes('today so far'))).toEqual([
            ...Array<boolean>(6).fill(false),
            true,
        ])
    })

    it('gives the sold bars a day axis of their own, apart from the per-scan price axis', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(8, 10) } })
        const { wrapper } = await mountItem()
        const TIME_OF_DAY = /\d{1,2}:\d{2}/
        expect(chartData(wrapper, 'line').labels).toHaveLength(2)
        expect(chartData(wrapper, 'line').labels.every((label) => TIME_OF_DAY.test(label))).toBe(true)
        expect(chartData(wrapper, 'line').datasets[0]?.data).toEqual([500, 600])
        expect(chartData(wrapper, 'bar').labels).toHaveLength(3)
        expect(chartData(wrapper, 'bar').labels.some((label) => TIME_OF_DAY.test(label))).toBe(false)
    })

    it('leaves a day without a row out and a faction without a row that day empty', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500) },
            month: {
                [ALLIANCE]: [...daily(5, 5), ...daily(8, 8), ...daily(10, 10)],
                [HORDE]: daily(8, 8),
            },
        })
        const { wrapper } = await mountItem()
        expect(bars(wrapper)).toEqual([
            [5, 8, 10],
            [null, 8, null],
            [null, null, null],
        ])
    })

    it('says so when the period has no estimated sales', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 3) } })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart-line').exists()).toBe(true)
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).toContain('No estimated sales in this period.')
    })

    it('draws the prices while the sales still load, without the empty text', async () => {
        const answer = (path: string, options: { params: { query?: { range?: string } } }) => {
            if (path === ITEM) return Promise.resolve({ data: { data: THREE } })
            if (path === HISTORY && options.params.query?.range === 'week') {
                return Promise.resolve({ data: { data: scans(500) } })
            }
            return new Promise(() => undefined)
        }
        get.mockImplementation(answer)
        const { wrapper } = await mountItem()
        expect(chartData(wrapper, 'line').datasets[0]?.data).toEqual([500, 600])
        expect(wrapper.find('.history-charts--busy').exists()).toBe(false)
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
        expect(wrapper.find('.sold-history [role="progressbar"]').exists()).toBe(true)
        expect(wrapper.get('.sold-history').attributes('aria-busy')).toBe('true')
    })

    it('names the sold block by its heading and is not busy once the sales have arrived', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem()
        const block = wrapper.get('section.sold-history')
        expect(block.attributes('aria-label')).toBeUndefined()
        const heading = wrapper.get(`#${block.attributes('aria-labelledby') ?? ''}`)
        expect(heading.element.tagName).toBe('H3')
        expect(heading.text()).toBe('Units sold per day (estimated)')
        expect(block.attributes('aria-busy')).toBe('false')
        expect(block.find('[role="progressbar"]').exists()).toBe(false)
    })

    it('shows the sales of yesterday for an item with no price point in the range', async () => {
        respond({ item: THREE, month: { [ALLIANCE]: daily(1, 9) } })
        const { wrapper } = await mountItem('/items/42?range=day')
        expect(wrapper.find('.chart-line').exists()).toBe(false)
        expect(wrapper.text()).toContain('No price history for this variant in the range yet.')
        expect(bars(wrapper)[0]).toEqual([9])
        expect(wrapper.text()).not.toContain('No estimated sales')
    })

    it('shows the sales when every price request fails', async () => {
        const down = new ApiError(503, { code: 'unavailable', message: 'down' })
        respond({
            item: THREE,
            history: { [ALLIANCE]: down, [HORDE]: down, [NEUTRAL]: down },
            month: { [ALLIANCE]: daily(1, 10), [HORDE]: [], [NEUTRAL]: [] },
        })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart-line').exists()).toBe(false)
        expect(wrapper.findAll('[role="alert"]')).toHaveLength(3)
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(false)
        expect(bars(wrapper)[0]).toEqual([4, 5, 6, 7, 8, 9, 10])
    })

    it('does not hold the sales back while the prices still load', async () => {
        get.mockImplementation((path: string, options: { params: { query?: { range?: string } } }) => {
            if (path === ITEM) return Promise.resolve({ data: { data: THREE } })
            if (path === HISTORY && options.params.query?.range === 'month') {
                return Promise.resolve({ data: { data: daily(1, 10) } })
            }
            return new Promise(() => undefined)
        })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.chart-line').exists()).toBe(false)
        expect(bars(wrapper)[0]).toEqual([4, 5, 6, 7, 8, 9, 10])
        expect(wrapper.get('.sold-history').attributes('aria-busy')).toBe('false')
    })

    it('keeps the prices and the other factions when the sales of one faction fail, and retries them', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
            month: {
                [ALLIANCE]: new ApiError(503, { code: 'unavailable', message: 'down' }),
                [HORDE]: daily(9, 10),
            },
        })
        const { wrapper } = await mountItem()
        expect(chartData(wrapper, 'line').datasets.map((set) => set.data)).toEqual([
            [500, 600],
            [700, 800],
            [null, null],
        ])
        expect(bars(wrapper)).toEqual([
            [null, null],
            [9, 10],
            [null, null],
        ])
        const alerts = wrapper.findAll('[role="alert"]')
        expect(alerts).toHaveLength(1)
        expect(alerts[0]?.text()).toContain('The service is unavailable')
        expect(wrapper.text()).not.toContain('No estimated sales')
        // The alert stands in the sold block and says that it is the sales that are missing.
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(true)
        expect(wrapper.get('.sold-history').text()).toContain('The estimated sales could not be loaded.')

        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
            month: { [ALLIANCE]: daily(10, 10), [HORDE]: daily(9, 10) },
        })
        await alerts[0]
            ?.findAll('button')
            .find((button) => button.text() === 'Retry')
            ?.trigger('click')
        await flushPromises()
        expect(rangesOf(ALLIANCE)).toEqual(['week', 'month', 'month'])
        expect(bars(wrapper)[0]).toEqual([null, 10])
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    })

    it('shows only the errors when the sales of every faction fail', async () => {
        const down = new ApiError(503, { code: 'unavailable', message: 'down' })
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500) },
            month: { [ALLIANCE]: down, [HORDE]: down, [NEUTRAL]: down },
        })
        const { wrapper } = await mountItem()
        expect(chartData(wrapper, 'line').datasets[0]?.data).toEqual([500, 600])
        expect(wrapper.findAll('[role="alert"]')).toHaveLength(3)
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
    })
})

describe('ItemView estimated sales per day in a daily range', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(NOW) })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('draws every day of a month from the request the price lines make', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: daily(1, 10), [HORDE]: daily(9, 9) } })
        const { wrapper } = await mountItem('/items/42?range=month')
        expect(rangesOf(ALLIANCE)).toEqual(['month'])
        expect(bars(wrapper)).toEqual([
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            [null, null, null, null, null, null, null, null, 9, null],
            Array<null>(10).fill(null),
        ])
        expect(chartData(wrapper, 'bar').labels).toEqual(chartData(wrapper, 'line').labels)
        const fills = chartData(wrapper, 'bar').datasets[0]?.backgroundColor ?? []
        expect(fills[9]).not.toBe(fills[8])
        expect(soldRows(wrapper).map((row) => row.includes('today so far'))).toEqual([
            ...Array<boolean>(9).fill(false),
            true,
        ])
    })

    it('draws a quarter and all uncut', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: daily(1, 10) } })
        const quarter = await mountItem('/items/42?range=quarter')
        expect(rangesOf(ALLIANCE)).toEqual(['quarter'])
        expect(bars(quarter.wrapper)[0]).toHaveLength(10)
        quarter.wrapper.unmount()
        get.mockClear()
        const all = await mountItem('/items/42?range=all')
        expect(rangesOf(ALLIANCE)).toEqual(['all'])
        expect(bars(all.wrapper)[0]).toHaveLength(10)
    })

    it('shows a failed faction once, with the price lines', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: new ApiError(503, { code: 'unavailable', message: 'down' }), [HORDE]: daily(9, 10) },
        })
        const { wrapper } = await mountItem('/items/42?range=month')
        expect(wrapper.findAll('[role="alert"]')).toHaveLength(1)
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('The estimated sales could not be loaded.')
        expect(bars(wrapper)[1]).toEqual([9, 10])
    })

    it('does not claim there were no sales when a faction failed and the others have none', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: new ApiError(503, { code: 'unavailable', message: 'down' }) },
        })
        const { wrapper } = await mountItem('/items/42?range=month')
        expect(wrapper.findAll('[role="alert"]')).toHaveLength(1)
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
    })

    it('says so when the daily points carry no estimated sales', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: [historyPoint(dayAt(9), 1000)] } })
        const { wrapper } = await mountItem('/items/42?range=month')
        expect(wrapper.find('.chart-bar').exists()).toBe(false)
        expect(wrapper.text()).toContain('No estimated sales in this period.')
    })

    it('draws the month of prices from the points the week already loaded for its sales', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem()
        await click(wrapper, 'Month')
        await vi.waitFor(() => {
            expect(chartData(wrapper, 'line').datasets[0]?.data).toHaveLength(10)
        })
        await flushPromises()
        expect(bars(wrapper)[0]).toHaveLength(10)
        expect(rangesOf(ALLIANCE)).toEqual(['week', 'month'])
    })

    it('cuts the month already loaded when the range changes to a week, without asking again', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, month: { [ALLIANCE]: daily(1, 10) } })
        const { wrapper } = await mountItem('/items/42?range=month')
        expect(bars(wrapper)[0]).toHaveLength(10)
        await click(wrapper, 'Week')
        await vi.waitFor(() => {
            expect(bars(wrapper)[0]).toEqual([4, 5, 6, 7, 8, 9, 10])
        })
        await flushPromises()
        expect(rangesOf(ALLIANCE)).toEqual(['month', 'week'])
        await click(wrapper, 'Day')
        await vi.waitFor(() => {
            expect(bars(wrapper)[0]).toEqual([9, 10])
        })
        await flushPromises()
        expect(rangesOf(ALLIANCE)).toEqual(['month', 'week', 'day'])
    })
})
