import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'

import HistoryChart from '@/components/item/HistoryChart.vue'
import { buildHistorySeries } from '@/utils/history'

import { historyPoint, salesPoint } from '../../helpers/fixtures'
import { mountApp } from '../../helpers/mount'

vi.mock('vue-chartjs', async () => (await import('../../helpers/itemPage')).chartStubs())

const DAY_1 = '2026-12-01T00:00:00Z'
const DAY_2 = '2026-12-02T00:00:00Z'
const series = buildHistorySeries(
    { alliance: [historyPoint(DAY_1, 12345), historyPoint(DAY_2, 20000)] },
    { alliance: [salesPoint(DAY_1, 4), salesPoint(DAY_2, 1500)] },
    'min',
)

type Callback<T> = (arg: T) => string
interface ChartOptions {
    plugins: { tooltip: { callbacks: { title: Callback<{ dataIndex: number }[]>; label: Callback<unknown> } } }
    scales: {
        y: {
            ticks: { callback: Callback<number>; precision: number }
            beginAtZero: boolean
            afterFit: (axis: { width: number }) => void
        }
    }
}
interface ChartData {
    datasets: { label: string; data: (number | null)[]; borderColor: string; pointBackgroundColor: string[] }[]
}

const NOW = Date.parse('2026-12-02T10:00:00Z')

/** `now` fixes the clock of the chart; `null` leaves it to the clock of the page. */
async function mountChart(
    kind: 'price' | 'sold',
    withTime = false,
    now: number | null = NOW,
    more: Record<string, unknown> = {},
) {
    const { wrapper } = await mountApp(HistoryChart, {
        props: { kind, series, withTime, ...(now === null ? {} : { now }), ...more },
    })
    const stub = wrapper.findComponent({ name: 'line-stub' })
    return {
        wrapper,
        stub,
        options: () => stub.props('options') as ChartOptions,
        data: () => stub.props('data') as ChartData,
    }
}
const pointsOf = (chart: { data: () => ChartData }) => chart.data().datasets[0]?.pointBackgroundColor ?? []

describe('HistoryChart', () => {
    it('draws prices and sold units as the same line chart', async () => {
        const price = await mountChart('price')
        const sold = await mountChart('sold')
        expect(price.wrapper.find('.chart-line').exists()).toBe(true)
        expect(sold.wrapper.find('.chart-line').exists()).toBe(true)
        expect(sold.data().datasets.map((set) => set.label)).toEqual(price.data().datasets.map((set) => set.label))
        expect(sold.data().datasets.map((set) => set.borderColor)).toEqual(
            price.data().datasets.map((set) => set.borderColor),
        )
        expect(sold.data().datasets[0]?.data).toEqual([4, 1500])
    })

    it('draws a dataset per faction in its colour with the name as label', async () => {
        const { data } = await mountChart('price')
        expect(data().datasets.map((set) => set.label)).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(data().datasets[0]?.data).toEqual([12345, 20000])
        expect(data().datasets[1]?.data).toEqual([null, null])
    })

    it('formats prices as gold, silver and copper on the axis and in tooltips', async () => {
        const { options } = await mountChart('price')
        expect(options().scales.y.ticks.callback(12345)).toBe('1g 23s 45c')
        expect(options().scales.y.beginAtZero).toBe(false)
        expect(
            options().plugins.tooltip.callbacks.label({ dataset: { label: 'Alliance' }, parsed: { y: 12345 } }),
        ).toBe('Alliance: 1g 23s 45c')
    })

    it('formats sold units as whole counts and starts the axis at zero', async () => {
        const { options } = await mountChart('sold')
        expect(options().scales.y.ticks.callback(1500)).toBe('1,500')
        expect(options().scales.y.ticks.precision).toBe(0)
        expect(options().scales.y.beginAtZero).toBe(true)
        expect(options().plugins.tooltip.callbacks.label({ dataset: { label: 'Horde' }, parsed: { y: 7 } })).toBe(
            'Horde: 7',
        )
    })

    it('shows no value text for a gap and titles the tooltip with the time of the point', async () => {
        const { options } = await mountChart('price', true)
        expect(options().plugins.tooltip.callbacks.label({ dataset: { label: 'Horde' }, parsed: { y: null } })).toBe(
            'Horde: ',
        )
        expect(options().plugins.tooltip.callbacks.title([{ dataIndex: 0 }])).toContain('2026')
        expect(options().plugins.tooltip.callbacks.title([{ dataIndex: 9 }])).toBe('')
        expect(options().plugins.tooltip.callbacks.title([])).toBe('')
    })

    it('draws the sold point of the current UTC day lighter and says "today so far" in its tooltip', async () => {
        const chart = await mountChart('sold')
        const points = pointsOf(chart)
        expect(points).toHaveLength(2)
        expect(points[1]).not.toBe(points[0])
        expect(points[1]?.startsWith(points[0] ?? '?')).toBe(true)
        const title = chart.options().plugins.tooltip.callbacks.title
        expect(title([{ dataIndex: 1 }])).toContain('today so far')
        expect(title([{ dataIndex: 0 }])).not.toContain('today so far')
    })

    it('draws every point in full when no point lies on the current UTC day', async () => {
        const chart = await mountChart('sold', false, Date.parse('2026-12-03T00:00:00Z'))
        expect(new Set(pointsOf(chart)).size).toBe(1)
        expect(chart.options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])).not.toContain('today so far')
    })

    it('marks no point of a per-scan sold chart: a scan of today is complete', async () => {
        const chart = await mountChart('sold', true)
        expect(new Set(pointsOf(chart)).size).toBe(1)
        expect(chart.options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])).not.toContain('today so far')
    })

    it('does not mark a point of a price line as partial', async () => {
        const chart = await mountChart('price')
        expect(new Set(pointsOf(chart)).size).toBe(1)
        expect(chart.options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])).not.toContain('today so far')
    })

    it('reports the width its value axis needs and takes the agreed width when that is wider', async () => {
        const narrow = await mountChart('sold', false, NOW, { axisWidth: 90 })
        const axis = { width: 41.5 }
        narrow.options().scales.y.afterFit(axis)
        expect(axis.width).toBe(90)
        expect(narrow.wrapper.emitted('axis-width')).toEqual([[42]])

        const wide = await mountChart('price', false, NOW, { axisWidth: 30 })
        const own = { width: 77 }
        wide.options().scales.y.afterFit(own)
        expect(own.width).toBe(77)
        expect(wide.wrapper.emitted('axis-width')).toEqual([[77]])
    })

    it('needs no room for its value axis once it is gone', async () => {
        const reported = vi.fn()
        const { wrapper, options } = await mountChart('sold', false, NOW, { 'onAxis-width': reported })
        options().scales.y.afterFit({ width: 50 })
        wrapper.unmount()
        expect(reported.mock.calls).toEqual([[50], [0]])
    })

    it('follows a theme change', async () => {
        const { wrapper, stub, data } = await mountChart('price')
        const colorOf = () => data().datasets[0]?.borderColor
        const dark = colorOf()
        wrapper.vm.$vuetify.theme.change('light')
        await flushPromises()
        expect(colorOf()).not.toBe(dark)
        expect(colorOf()).toBe('#1b5fc2')
        const options = stub.props('options') as {
            plugins: { legend: { labels: { color: string } } }
            scales: { y: { grid: { color: string } } }
        }
        expect(options.plugins.legend.labels.color).toBe('#000')
        // The grid is the text colour made translucent, in a short hex colour too.
        expect(options.scales.y.grid.color).toBe('#00000026')
    })
})

describe('HistoryChart over time', () => {
    afterEach(() => {
        vi.useRealTimers()
    })

    async function mountClockChart(at: string) {
        vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] })
        vi.setSystemTime(Date.parse(at))
        return mountChart('sold', false, null)
    }

    it('moves the today mark on when the page stays open across UTC midnight', async () => {
        const chart = await mountClockChart('2026-12-02T23:59:30Z')
        const title = () => chart.options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])
        expect(title()).toContain('today so far')
        await vi.advanceTimersByTimeAsync(60_000)
        expect(title()).not.toContain('today so far')
    })

    it('does not rebuild the sold chart every minute, only when the UTC day changes', async () => {
        const chart = await mountClockChart('2026-12-02T10:00:00Z')
        const before = chart.stub.props('data')
        await vi.advanceTimersByTimeAsync(5 * 60_000)
        expect(chart.stub.props('data')).toBe(before)
        await vi.advanceTimersByTimeAsync(14 * 60 * 60_000)
        expect(chart.stub.props('data')).not.toBe(before)
    })

    it('draws the point of a day in full once midnight has passed', async () => {
        const chart = await mountClockChart('2026-12-02T10:00:00Z')
        const [first, second] = pointsOf(chart)
        expect(first).not.toBe(second)
        await vi.advanceTimersByTimeAsync(14 * 60 * 60_000)
        const [afterFirst, afterSecond] = pointsOf(chart)
        expect(afterFirst).toBe(afterSecond)
    })
})
