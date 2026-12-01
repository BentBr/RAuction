import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'

import HistoryChart from '@/components/item/HistoryChart.vue'
import { buildHistorySeries } from '@/utils/history'

import { historyPoint } from '../../helpers/fixtures'
import { mountApp } from '../../helpers/mount'

vi.mock('vue-chartjs', async () => {
    const { defineComponent, h } = await import('vue')
    const chart = (name: string) =>
        defineComponent({
            name: `${name}-stub`,
            props: ['data', 'options'],
            setup: (props) => () => h('div', { class: `chart-${name}`, 'data-chart': JSON.stringify(props.data) }),
        })
    return { Line: chart('line'), Bar: chart('bar') }
})

const series = buildHistorySeries(
    {
        alliance: [
            historyPoint('2026-12-01T00:00:00Z', 12345, { estimated_sold: 4 }),
            historyPoint('2026-12-02T00:00:00Z', 20000, { estimated_sold: 1500 }),
        ],
    },
    'min',
)

type Callback<T> = (arg: T) => string
interface ChartOptions {
    plugins: { tooltip: { callbacks: { title: Callback<{ dataIndex: number }[]>; label: Callback<unknown> } } }
    scales: { y: { ticks: { callback: Callback<number> }; beginAtZero: boolean } }
}

const NOW = Date.parse('2026-12-02T10:00:00Z')

async function mountChart(kind: 'price' | 'sold', withTime = false, now = NOW) {
    const { wrapper } = await mountApp(HistoryChart, { props: { kind, series, withTime, now } })
    const stub = wrapper.findComponent({ name: kind === 'price' ? 'line-stub' : 'bar-stub' })
    return { wrapper, stub, options: () => stub.props('options') as ChartOptions }
}

describe('HistoryChart', () => {
    it('draws a line chart for prices and a bar chart for sold units', async () => {
        expect((await mountChart('price')).wrapper.find('.chart-line').exists()).toBe(true)
        expect((await mountChart('sold')).wrapper.find('.chart-bar').exists()).toBe(true)
    })

    it('draws a dataset per faction in its colour with the name as label', async () => {
        const { stub } = await mountChart('price')
        const data = stub.props('data') as { datasets: { label: string; data: (number | null)[] }[] }
        expect(data.datasets.map((set) => set.label)).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(data.datasets[0]?.data).toEqual([12345, 20000])
        expect(data.datasets[1]?.data).toEqual([null, null])
    })

    it('formats prices as gold, silver and copper on the axis and in tooltips', async () => {
        const { options } = await mountChart('price')
        expect(options().scales.y.ticks.callback(12345)).toBe('1g 23s 45c')
        expect(
            options().plugins.tooltip.callbacks.label({ dataset: { label: 'Alliance' }, parsed: { y: 12345 } }),
        ).toBe('Alliance: 1g 23s 45c')
    })

    it('formats sold units as counts and starts the axis at zero', async () => {
        const { options } = await mountChart('sold')
        expect(options().scales.y.ticks.callback(1500)).toBe('1,500')
        expect(options().scales.y.beginAtZero).toBe(true)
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

    it('draws the bar of the current UTC day lighter and says "today so far" in its tooltip', async () => {
        const { stub, options } = await mountChart('sold')
        const data = stub.props('data') as { datasets: { backgroundColor: string[] }[] }
        const fills = data.datasets[0]?.backgroundColor ?? []
        expect(fills).toHaveLength(2)
        expect(fills[1]).not.toBe(fills[0])
        expect(fills[1]?.startsWith(fills[0] ?? '?')).toBe(true)
        const title = options().plugins.tooltip.callbacks.title
        expect(title([{ dataIndex: 1 }])).toContain('today so far')
        expect(title([{ dataIndex: 0 }])).not.toContain('today so far')
    })

    it('draws every bar in full when no point lies on the current UTC day', async () => {
        const { stub, options } = await mountChart('sold', false, Date.parse('2026-12-03T00:00:00Z'))
        const data = stub.props('data') as { datasets: { backgroundColor: string[] }[] }
        expect(new Set(data.datasets[0]?.backgroundColor).size).toBe(1)
        expect(options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])).not.toContain('today so far')
    })

    it('moves the today mark on when the page stays open across UTC midnight', async () => {
        vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] })
        try {
            vi.setSystemTime(Date.parse('2026-12-02T23:59:30Z'))
            const { wrapper } = await mountApp(HistoryChart, { props: { kind: 'sold', series, withTime: false } })
            const title = () =>
                (
                    wrapper.findComponent({ name: 'bar-stub' }).props('options') as ChartOptions
                ).plugins.tooltip.callbacks.title([{ dataIndex: 1 }])
            expect(title()).toContain('today so far')
            await vi.advanceTimersByTimeAsync(60_000)
            expect(title()).not.toContain('today so far')
        } finally {
            vi.useRealTimers()
        }
    })

    it('does not mark a point of a price line as partial', async () => {
        const { options } = await mountChart('price')
        expect(options().plugins.tooltip.callbacks.title([{ dataIndex: 1 }])).not.toContain('today so far')
    })

    it('follows a theme change', async () => {
        const { wrapper, stub } = await mountChart('price')
        const colorOf = () => (stub.props('data') as { datasets: { borderColor: string }[] }).datasets[0]?.borderColor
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

    async function mountClockChart(kind: 'price' | 'sold') {
        vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] })
        vi.setSystemTime(Date.parse('2026-12-02T10:00:00Z'))
        const { wrapper } = await mountApp(HistoryChart, { props: { kind, series, withTime: false } })
        return wrapper.findComponent({ name: kind === 'price' ? 'line-stub' : 'bar-stub' })
    }

    it('does not rebuild the sold chart every minute, only when the UTC day changes', async () => {
        const stub = await mountClockChart('sold')
        const before = stub.props('data')
        await vi.advanceTimersByTimeAsync(5 * 60_000)
        expect(stub.props('data')).toBe(before)
        await vi.advanceTimersByTimeAsync(14 * 60 * 60_000)
        expect(stub.props('data')).not.toBe(before)
    })

    it('marks the bar of a new current day as unfinished when midnight passes', async () => {
        const stub = await mountClockChart('sold')
        const colorsOf = () =>
            (stub.props('data') as { datasets: { backgroundColor: string[] }[] }).datasets[0]?.backgroundColor ?? []
        const [first, second] = colorsOf()
        expect(first).not.toBe(second)
        await vi.advanceTimersByTimeAsync(14 * 60 * 60_000)
        const [afterFirst, afterSecond] = colorsOf()
        expect(afterFirst).toBe(afterSecond)
    })
})
