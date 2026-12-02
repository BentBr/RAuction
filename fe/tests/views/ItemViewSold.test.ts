import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import { historyPoint, salesPoint } from '../helpers/fixtures'
import {
    ALLIANCE,
    chartData,
    chartValues,
    hasChart,
    HISTORY,
    HORDE,
    ITEM,
    itemPage,
    NEUTRAL,
    SALES,
    THREE,
} from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)
type Page = Awaited<ReturnType<typeof mountItem>>['wrapper']

const NOW = '2026-12-10T15:00:00Z'
const T1 = '2026-12-10T10:00:00Z'
const T2 = '2026-12-10T11:00:00Z'
const T3 = '2026-12-10T12:00:00Z'
const TIME_OF_DAY = /\d{1,2}:\d{2}/
const dayAt = (date: number): string => `2026-12-${String(date).padStart(2, '0')}T00:00:00Z`
/** Two scans of today with a price. */
const scans = (price: number) => [historyPoint(T1, price), historyPoint(T2, price + 100)]
/** The sales of the same two scans. */
const scanSales = (first: number, second: number) => [salesPoint(T1, first), salesPoint(T2, second)]
/** One daily sales point per December day from `from` to `to`; the day of the month is its sold figure. */
const dailySales = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, index) => salesPoint(dayAt(from + index), from + index))
const dailyPrices = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, index) => historyPoint(dayAt(from + index), 1000))
const down = () => new ApiError(503, { code: 'unavailable', message: 'down' })

const soldTable = (wrapper: Page) => wrapper.get('.sold-history table')
const soldRows = (wrapper: Page) =>
    soldTable(wrapper)
        .findAll('tbody th')
        .map((row) => row.text())
const rangesOf = (path: string, house = ALLIANCE) =>
    callsTo(path)
        .filter((call) => call.params.path['house_id'] === house)
        .map((call) => call.params.query['range'])
const click = (wrapper: Page, label: string) =>
    wrapper
        .findAll('button')
        .find((button) => button.text() === label)
        ?.trigger('click')
/** Answer the item, and one of the two history routes; the other one never answers. */
function answerOnly(path: string, points: unknown[]): void {
    get.mockImplementation((asked: string) => {
        if (asked === ITEM) return Promise.resolve({ data: { data: THREE } })
        if (asked === path) return Promise.resolve({ data: { data: points } })
        return new Promise(() => undefined)
    })
}

describe('ItemView estimated sales', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(NOW) })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('draws the sales as lines per faction, like the prices', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
            sales: { [ALLIANCE]: scanSales(0, 3), [HORDE]: scanSales(2, 0) },
        })
        const { wrapper } = await mountItem()
        const sold = chartData(wrapper, 'sold')
        expect(sold.datasets.map((set) => set.label)).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(chartValues(wrapper, 'sold')).toEqual([
            [0, 3],
            [2, 0],
            [null, null],
        ])
        expect(sold.datasets.map((set) => set.borderColor)).toEqual(
            chartData(wrapper, 'price').datasets.map((set) => set.borderColor),
        )
    })

    it.each(['day', 'week', 'all'])('asks prices and sales for the range %s', async (range) => {
        respond({ item: THREE })
        await mountItem(`/items/42?range=${range}`)
        for (const house of [ALLIANCE, HORDE, NEUTRAL]) {
            expect(rangesOf(HISTORY, house)).toEqual([range])
            expect(rangesOf(SALES, house)).toEqual([range])
        }
        expect(callsTo(SALES)[0]?.params).toEqual({
            path: { house_id: ALLIANCE, item_id: 42 },
            query: { variant: '', range },
        })
    })

    it('switches both charts when the range changes', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500) },
            sales: { [ALLIANCE]: scanSales(1, 2) },
        })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('Units sold per scan (estimated)')
        respond({
            item: THREE,
            history: { [ALLIANCE]: dailyPrices(8, 10) },
            sales: { [ALLIANCE]: dailySales(8, 10) },
        })
        await click(wrapper, 'All')
        await vi.waitFor(() => {
            expect(chartValues(wrapper, 'sold')[0]).toEqual([8, 9, 10])
        })
        await flushPromises()
        expect(chartValues(wrapper, 'price')[0]).toEqual([1000, 1000, 1000])
        expect(rangesOf(HISTORY)).toEqual(['week', 'all'])
        expect(rangesOf(SALES)).toEqual(['week', 'all'])
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
        await click(wrapper, 'Day')
        await flushPromises()
        expect(rangesOf(HISTORY)).toEqual(['week', 'all', 'day'])
        expect(rangesOf(SALES)).toEqual(['week', 'all', 'day'])
        expect(wrapper.text()).toContain('Units sold per scan (estimated)')
    })

    it('puts both charts on one time axis, with a point for a scan in which the variant sold out', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: [historyPoint(T3, 900)] },
            // At T3 the Alliance house lists the variant no more: it has a sales point and no price.
            sales: { [ALLIANCE]: [...scanSales(0, 2), salesPoint(T3, 5)], [HORDE]: [salesPoint(T3, 1)] },
        })
        const { wrapper } = await mountItem()
        const price = chartData(wrapper, 'price')
        const sold = chartData(wrapper, 'sold')
        expect(price.labels).toHaveLength(3)
        expect(sold.labels).toEqual(price.labels)
        expect(price.labels.every((label) => TIME_OF_DAY.test(label))).toBe(true)
        expect(chartValues(wrapper, 'price')).toEqual([
            [500, 600, null],
            [null, null, 900],
            [null, null, null],
        ])
        expect(chartValues(wrapper, 'sold')).toEqual([
            [0, 2, 5],
            [null, null, 1],
            [null, null, null],
        ])
    })

    it('keeps the axis of the sales for a variant with sales and no price point in the range', async () => {
        respond({ item: THREE, sales: { [ALLIANCE]: [salesPoint(T1, 4)] } })
        const { wrapper } = await mountItem('/items/42?range=day')
        expect(hasChart(wrapper, 'price')).toBe(false)
        expect(wrapper.text()).toContain('No price history for this variant in the range yet.')
        expect(chartValues(wrapper, 'sold')[0]).toEqual([4])
        expect(wrapper.text()).not.toContain('No estimated sales')
    })

    it('says what a point is in the heading and names the block by it', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(1, 2) } })
        const { wrapper } = await mountItem('/items/42?range=day')
        const block = wrapper.get('section.sold-history')
        const heading = wrapper.get(`#${block.attributes('aria-labelledby') ?? ''}`)
        expect(heading.element.tagName).toBe('H3')
        expect(heading.text()).toBe('Units sold per scan (estimated)')
        expect(block.attributes('aria-busy')).toBe('false')
        expect(block.find('[role="progressbar"]').exists()).toBe(false)
    })

    it('gives the total per faction as text and lists no scans', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500) },
            sales: { [ALLIANCE]: scanSales(1200, 300), [HORDE]: scanSales(0, 0) },
        })
        const { wrapper } = await mountItem()
        const table = soldTable(wrapper)
        expect(table.text()).toContain('Estimated units sold in the range, per faction')
        // One row of totals under the faction names: no period column, no empty body, no footer.
        expect(table.findAll('thead th').map((cell) => cell.text())).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(table.findAll('tbody')).toHaveLength(1)
        expect(table.findAll('tbody tr')).toHaveLength(1)
        expect(table.findAll('tbody td').map((cell) => cell.text())).toEqual(['1,500', '0', '—'])
        expect(table.find('tbody th').exists()).toBe(false)
        expect(table.find('tfoot').exists()).toBe(false)
        expect(table.text()).not.toContain('Period')
        expect(table.text()).not.toContain('today so far')
    })

    it('draws every stored day for all, on a date axis, and marks today as unfinished', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: dailyPrices(8, 10) },
            sales: { [ALLIANCE]: dailySales(8, 10), [HORDE]: dailySales(9, 9) },
        })
        const { wrapper } = await mountItem('/items/42?range=all')
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
        expect(chartValues(wrapper, 'sold')).toEqual([
            [8, 9, 10],
            [null, 9, null],
            [null, null, null],
        ])
        const sold = chartData(wrapper, 'sold')
        expect(sold.labels).toEqual(chartData(wrapper, 'price').labels)
        expect(sold.labels.some((label) => TIME_OF_DAY.test(label))).toBe(false)
        const points = sold.datasets[0]?.pointBackgroundColor ?? []
        expect(points[1]).toBe(points[0])
        expect(points[2]).not.toBe(points[0])
        expect(soldRows(wrapper).map((row) => row.includes('today so far'))).toEqual([false, false, true])
        expect(soldTable(wrapper).get('tfoot tr').text()).toBe('Total in range279—')
        expect(soldTable(wrapper).findAll('thead th')[0]?.text()).toBe('Period')
        expect(soldTable(wrapper).findAll('tbody')).toHaveLength(1)
    })

    it('does not mark the scans of today as unfinished', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(1, 2) } })
        const { wrapper } = await mountItem()
        expect(new Set(chartData(wrapper, 'sold').datasets[0]?.pointBackgroundColor).size).toBe(1)
    })

    it('says so when the variant was listed and nothing sold', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(0, 0) } })
        const { wrapper } = await mountItem()
        expect(hasChart(wrapper, 'price')).toBe(true)
        expect(hasChart(wrapper, 'sold')).toBe(false)
        expect(wrapper.get('.sold-history').text()).toContain('No estimated sales in this period.')
    })

    it('says so when the range has no sales point at all', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) } })
        const { wrapper } = await mountItem()
        expect(hasChart(wrapper, 'sold')).toBe(false)
        expect(wrapper.text()).toContain('No estimated sales in this period.')
    })
})

describe('ItemView estimated sales while loading and after an error', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(NOW) })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('draws the prices while the sales still load, without the empty text', async () => {
        answerOnly(HISTORY, scans(500))
        const { wrapper } = await mountItem()
        expect(chartValues(wrapper, 'price')[0]).toEqual([500, 600])
        expect(wrapper.find('.price-history .history-charts--busy').exists()).toBe(false)
        expect(wrapper.find('.price-history [role="progressbar"]').exists()).toBe(false)
        expect(hasChart(wrapper, 'sold')).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
        expect(wrapper.find('.sold-history [role="progressbar"]').exists()).toBe(true)
        expect(wrapper.get('.sold-history').attributes('aria-busy')).toBe('true')
    })

    it('does not hold the sales back while the prices still load', async () => {
        answerOnly(SALES, scanSales(1, 2))
        const { wrapper } = await mountItem()
        expect(hasChart(wrapper, 'price')).toBe(false)
        expect(wrapper.text()).not.toContain('No price history')
        expect(wrapper.find('.price-history [role="progressbar"]').exists()).toBe(true)
        expect(chartValues(wrapper, 'sold')[0]).toEqual([1, 2])
        expect(wrapper.get('.sold-history').attributes('aria-busy')).toBe('false')
    })

    it('shows the sales when every price request fails, and says the prices are missing', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: down(), [HORDE]: down(), [NEUTRAL]: down() },
            sales: { [ALLIANCE]: scanSales(1, 2) },
        })
        const { wrapper } = await mountItem()
        expect(hasChart(wrapper, 'price')).toBe(false)
        expect(wrapper.findAll('.price-history [role="alert"]')).toHaveLength(3)
        expect(wrapper.get('.price-history').text()).toContain('The price history could not be loaded.')
        expect(wrapper.text()).not.toContain('No price history')
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(false)
        expect(chartValues(wrapper, 'sold')[0]).toEqual([1, 2])
    })

    it('keeps the prices and the other factions when the sales of one faction fail, and retries them', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
            sales: { [ALLIANCE]: down(), [HORDE]: scanSales(9, 10) },
        })
        const { wrapper } = await mountItem()
        expect(chartValues(wrapper, 'price')).toEqual([
            [500, 600],
            [700, 800],
            [null, null],
        ])
        expect(chartValues(wrapper, 'sold')).toEqual([
            [null, null],
            [9, 10],
            [null, null],
        ])
        const alerts = wrapper.findAll('[role="alert"]')
        expect(alerts).toHaveLength(1)
        expect(alerts[0]?.text()).toContain('The service is unavailable')
        // The alert stands in the sold block and says that it is the sales that are missing.
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(true)
        expect(wrapper.get('.sold-history').text()).toContain('The estimated sales could not be loaded.')
        expect(wrapper.text()).not.toContain('The price history could not be loaded.')
        expect(wrapper.text()).not.toContain('No estimated sales')

        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
            sales: { [ALLIANCE]: scanSales(0, 4), [HORDE]: scanSales(9, 10) },
        })
        await alerts[0]
            ?.findAll('button')
            .find((button) => button.text() === 'Retry')
            ?.trigger('click')
        await flushPromises()
        expect(rangesOf(SALES)).toEqual(['week', 'week'])
        expect(rangesOf(HISTORY)).toEqual(['week'])
        expect(chartValues(wrapper, 'sold')[0]).toEqual([0, 4])
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    })

    it('shows only the errors when the sales of every faction fail', async () => {
        respond({
            item: THREE,
            history: { [ALLIANCE]: scans(500) },
            sales: { [ALLIANCE]: down(), [HORDE]: down(), [NEUTRAL]: down() },
        })
        const { wrapper } = await mountItem()
        expect(chartValues(wrapper, 'price')[0]).toEqual([500, 600])
        expect(wrapper.findAll('.sold-history [role="alert"]')).toHaveLength(3)
        expect(hasChart(wrapper, 'sold')).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
    })

    it('does not claim there were no sales when a faction failed and the others have none', async () => {
        respond({ item: THREE, sales: { [ALLIANCE]: down(), [HORDE]: scanSales(0, 0) } })
        const { wrapper } = await mountItem('/items/42?range=all')
        expect(wrapper.findAll('[role="alert"]')).toHaveLength(1)
        expect(hasChart(wrapper, 'sold')).toBe(false)
        expect(wrapper.text()).not.toContain('No estimated sales')
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
    })

    it('keeps the sold chart of the range before, dimmed, while another range loads', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(1, 2) } })
        const { wrapper } = await mountItem()
        get.mockReturnValue(new Promise(() => undefined))
        await click(wrapper, 'All')
        await vi.waitFor(() => {
            expect(wrapper.find('.sold-history .history-charts--busy').exists()).toBe(true)
        })
        expect(chartValues(wrapper, 'sold')[0]).toEqual([1, 2])
        // The heading and the axis still describe the points on screen.
        expect(wrapper.text()).toContain('Units sold per scan (estimated)')
        expect(chartData(wrapper, 'sold').labels.every((label) => TIME_OF_DAY.test(label))).toBe(true)
        expect(wrapper.text()).not.toContain('No estimated sales')
    })
})

describe('ItemView history charts side by side', () => {
    beforeEach(() => {
        get.mockReset()
    })

    interface Axis {
        width: number
    }
    const fitOf = (wrapper: Page, index: number) =>
        (
            wrapper.findAllComponents({ name: 'line-stub' })[index]?.props('options') as {
                scales: { y: { afterFit: (axis: Axis) => void } }
            }
        ).scales.y.afterFit
    /** Lay a chart out with the width its own value labels need; gives the width the axis takes. */
    function fit(wrapper: Page, index: number, needed: number): number {
        const axis = { width: needed }
        fitOf(wrapper, index)(axis)
        return axis.width
    }

    it('gives the value axes of both charts the width of the wider one, so the points line up', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(1, 2) } })
        const { wrapper } = await mountItem()
        expect(fit(wrapper, 0, 81.2)).toBe(82)
        expect(fit(wrapper, 1, 30)).toBe(30)
        await flushPromises()
        expect(fit(wrapper, 1, 30)).toBe(82)
        expect(fit(wrapper, 0, 82)).toBe(82)
    })

    it('gives the room of the sold chart back when it is gone', async () => {
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) }, sales: { [ALLIANCE]: scanSales(1, 2) } })
        const { wrapper } = await mountItem()
        fit(wrapper, 1, 120)
        await flushPromises()
        expect(fit(wrapper, 0, 60)).toBe(120)
        respond({ item: THREE, history: { [ALLIANCE]: scans(500) } })
        await click(wrapper, 'Day')
        await vi.waitFor(() => {
            expect(hasChart(wrapper, 'sold')).toBe(false)
        })
        await flushPromises()
        expect(fit(wrapper, 0, 60)).toBe(60)
    })
})
