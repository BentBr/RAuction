import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import { historyPoint, salesPoint } from '../helpers/fixtures'
import { ALLIANCE, chartData, chartValues, HISTORY, HORDE, itemPage, NEUTRAL, SALES, THREE } from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, mountItem } = itemPage(get)
type Page = Awaited<ReturnType<typeof mountItem>>['wrapper']

const TIME_OF_DAY = /\d{1,2}:\d{2}/
const T1 = '2026-12-10T10:00:00Z'
const T2 = '2026-12-10T11:00:00Z'
const D1 = '2026-12-08T00:00:00Z'
const D2 = '2026-12-09T00:00:00Z'
const scans = (price: number) => [historyPoint(T1, price), historyPoint(T2, price + 100)]
const days = (price: number) => [historyPoint(D1, price), historyPoint(D2, price + 100)]
const WEEK_PRICES = [
    [500, 600],
    [700, 800],
    [null, null],
]
const WEEK_SOLD = [
    [1, 2],
    [3, 4],
    [null, null],
]
const ALL_PRICES = [
    [1000, 1100],
    [2000, 2100],
    [null, null],
]

interface Call {
    params: { path: { house_id?: number }; query?: { range?: string } }
}
type Answer = unknown[] | ApiError

/**
 * The item page on a week with prices and sales of two factions, then a click on "All" whose six
 * requests stay open until the test answers them one by one.
 */
async function switchToAll() {
    respond({
        item: THREE,
        history: { [ALLIANCE]: scans(500), [HORDE]: scans(700) },
        sales: {
            [ALLIANCE]: [salesPoint(T1, 1), salesPoint(T2, 2)],
            [HORDE]: [salesPoint(T1, 3), salesPoint(T2, 4)],
        },
    })
    const { wrapper } = await mountItem()
    const open = new Map<string, (answer: Answer) => void>()
    const before = get.getMockImplementation()
    get.mockImplementation((path: string, options: Call) => {
        if ((path !== HISTORY && path !== SALES) || options.params.query?.range !== 'all')
            return before?.(path, options)
        return new Promise((resolve, reject) => {
            open.set(`${path}:${String(options.params.path.house_id)}`, (answer) => {
                if (answer instanceof ApiError) reject(answer)
                else resolve({ data: { data: answer } })
            })
        })
    })
    await wrapper
        .findAll('button')
        .find((button) => button.text() === 'All')
        ?.trigger('click')
    await vi.waitFor(() => {
        expect(open.size).toBe(6)
    })
    async function answer(path: string, house: number, points: Answer): Promise<void> {
        open.get(`${path}:${String(house)}`)?.(points)
        await flushPromises()
    }
    return { wrapper, answer }
}

function expectWeekOnScreen(wrapper: Page): void {
    expect(chartValues(wrapper, 'price')).toEqual(WEEK_PRICES)
    expect(chartValues(wrapper, 'sold')).toEqual(WEEK_SOLD)
    expect(chartData(wrapper, 'sold').labels).toEqual(chartData(wrapper, 'price').labels)
    expect(chartData(wrapper, 'price').labels.every((label) => TIME_OF_DAY.test(label))).toBe(true)
    expect(wrapper.text()).toContain('Units sold per scan (estimated)')
    // Both charts are dimmed, whichever request is still open.
    expect(wrapper.find('.price-history .history-charts--busy').exists()).toBe(true)
    expect(wrapper.find('.sold-history .history-charts--busy').exists()).toBe(true)
}

describe('ItemView change of the history range', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('keeps both charts of the range before, with every faction, when the sales of one faction answer first', async () => {
        const { wrapper, answer } = await switchToAll()
        await answer(SALES, ALLIANCE, [salesPoint(D1, 8), salesPoint(D2, 9)])
        expectWeekOnScreen(wrapper)
        expect(wrapper.text()).not.toContain('No price history')
        expect(wrapper.text()).not.toContain('No estimated sales')
    })

    it('switches both charts at once when the last answer of the new range is in', async () => {
        const { wrapper, answer } = await switchToAll()
        await answer(HISTORY, ALLIANCE, days(1000))
        await answer(HISTORY, HORDE, days(2000))
        await answer(SALES, ALLIANCE, [salesPoint(D1, 8), salesPoint(D2, 9)])
        await answer(SALES, HORDE, [salesPoint(D1, 5), salesPoint(D2, 6)])
        await answer(SALES, NEUTRAL, [])
        expectWeekOnScreen(wrapper)

        await answer(HISTORY, NEUTRAL, [])
        expect(chartValues(wrapper, 'price')).toEqual(ALL_PRICES)
        expect(chartValues(wrapper, 'sold')).toEqual([
            [8, 9],
            [5, 6],
            [null, null],
        ])
        expect(chartData(wrapper, 'sold').labels).toEqual(chartData(wrapper, 'price').labels)
        expect(chartData(wrapper, 'price').labels.some((label) => TIME_OF_DAY.test(label))).toBe(false)
        expect(wrapper.text()).toContain('Units sold per day (estimated)')
        expect(wrapper.find('.history-charts--busy').exists()).toBe(false)
        expect(wrapper.find('.price-history [role="progressbar"]').exists()).toBe(false)
        expect(wrapper.find('.sold-history [role="progressbar"]').exists()).toBe(false)
    })

    it('shows the new range without the request that failed, and says which chart and faction miss it', async () => {
        const { wrapper, answer } = await switchToAll()
        await answer(HISTORY, ALLIANCE, days(1000))
        await answer(HISTORY, HORDE, days(2000))
        await answer(HISTORY, NEUTRAL, [])
        await answer(SALES, ALLIANCE, [salesPoint(D1, 8), salesPoint(D2, 9)])
        await answer(SALES, NEUTRAL, [])
        expectWeekOnScreen(wrapper)

        await answer(SALES, HORDE, new ApiError(503, { code: 'unavailable', message: 'down' }))
        expect(chartValues(wrapper, 'price')).toEqual(ALL_PRICES)
        expect(chartValues(wrapper, 'sold')).toEqual([
            [8, 9],
            [null, null],
            [null, null],
        ])
        expect(chartData(wrapper, 'sold').labels).toEqual(chartData(wrapper, 'price').labels)
        expect(wrapper.find('.history-charts--busy').exists()).toBe(false)
        const failures = wrapper.findAll('.history-block__failure')
        expect(failures).toHaveLength(1)
        expect(failures[0]?.text()).toContain('Horde')
        expect(failures[0]?.text()).toContain('The estimated sales could not be loaded.')
        expect(wrapper.get('.sold-history').find('[role="alert"]').exists()).toBe(true)
        expect(wrapper.find('.price-history [role="alert"]').exists()).toBe(false)
    })

    it('shows each answer as it comes when the range before had nothing to keep', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        get.mockImplementation((path: string, options: Call) =>
            path === HISTORY && options.params.path.house_id === ALLIANCE
                ? Promise.resolve({ data: { data: days(1000) } })
                : new Promise(() => undefined),
        )
        await wrapper
            .findAll('button')
            .find((button) => button.text() === 'All')
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(chartValues(wrapper, 'price')[0]).toEqual([1000, 1100])
        })
    })
})
