import { flushPromises, type VueWrapper } from '@vue/test-utils'
import type { Mock } from 'vitest'

import { ApiError } from '@/api/errors'
import type { HistoryPoint, ItemTooltip, Listing, RulesetDeal, RulesetItemDetail, SalesPoint } from '@/api/types'
import ItemView from '@/views/ItemView.vue'

import { factionDetail, rulesetItemDetail } from './fixtures'
import { mountApp, withRuleset } from './mount'

export const ITEM = '/api/v1/rulesets/{key}/items/{item_id}'
export const HISTORY = '/api/v1/markets/{house_id}/items/{item_id}/history'
export const SALES = '/api/v1/markets/{house_id}/items/{item_id}/sales'
export const TOOLTIP = '/api/v1/items/{item_id}/tooltip'
export const DEALS = '/api/v1/rulesets/{key}/deals'
export const LISTINGS = '/api/v1/markets/{house_id}/items/{item_id}/listings'
export const ALLIANCE = 110
export const HORDE = 113
export const NEUTRAL = 116

export interface Setup {
    item?: RulesetItemDetail | ApiError
    history?: Record<number, HistoryPoint[] | ApiError>
    /** The estimated sales per house; a house without an entry has none. */
    sales?: Record<number, SalesPoint[] | ApiError>
    listings?: Record<number, Listing[] | ApiError>
    listingsTotal?: number
    /** The item's tooltip answer; an item page without it shows no details. */
    tooltip?: ItemTooltip | ApiError
    /** The item's suggested buys; none without it. */
    deals?: RulesetDeal[] | ApiError
}

/** The item page of a faction-wide item that every faction lists. */
export const THREE = rulesetItemDetail(
    42,
    {
        alliance: factionDetail(150000),
        horde: factionDetail(90000, undefined, { house_id: HORDE }),
        neutral: factionDetail(120000, undefined, { house_id: NEUTRAL }),
    },
    { name: 'Thunderfury', quality: 'LEGENDARY' },
)

/** The `vue-chartjs` module with stand-ins that render the data they are given, for `vi.mock`. */
export async function chartStubs() {
    const { defineComponent, h } = await import('vue')
    const chart = (name: string) =>
        defineComponent({
            name: `${name}-stub`,
            props: ['data', 'options'],
            setup: (props) => () =>
                h('div', { class: `chart chart-${name}`, 'data-chart': JSON.stringify(props.data) }),
        })
    return { Line: chart('line') }
}

export type ChartKind = 'price' | 'sold'
const CHART: Record<ChartKind, string> = {
    price: '.price-history .chart-line',
    sold: '.sold-history .chart-line',
}
export interface DrawnChart {
    labels: string[]
    datasets: { label: string; data: (number | null)[]; borderColor?: string; pointBackgroundColor?: string[] }[]
}

/** Whether the price chart or the sold chart of the item page is drawn. */
export function hasChart(wrapper: VueWrapper, kind: ChartKind): boolean {
    return wrapper.find(CHART[kind]).exists()
}

/** What the price chart or the sold chart of the item page draws. */
export function chartData(wrapper: VueWrapper, kind: ChartKind): DrawnChart {
    return JSON.parse(wrapper.get(CHART[kind]).attributes('data-chart') ?? '{}') as DrawnChart
}

/** The values per faction that a chart of the item page draws. */
export function chartValues(wrapper: VueWrapper, kind: ChartKind): (number | null)[][] {
    return chartData(wrapper, kind).datasets.map((set) => set.data)
}

interface HistoryCall {
    params: { path: { house_id?: number } }
}

/** Answer and inspect the calls of the item page against the mocked client `get`. */
export function itemPage(get: Mock) {
    function respond(setup: Setup): void {
        get.mockImplementation((path: string, options: HistoryCall) => {
            const house = options.params.path.house_id ?? 0
            if (path === ITEM) {
                return setup.item instanceof ApiError
                    ? Promise.reject(setup.item)
                    : Promise.resolve({ data: { data: setup.item } })
            }
            if (path === TOOLTIP) {
                if (setup.tooltip === undefined) return Promise.reject(new Error('no tooltip'))
                return setup.tooltip instanceof ApiError
                    ? Promise.reject(setup.tooltip)
                    : Promise.resolve({ data: { data: setup.tooltip } })
            }
            if (path === DEALS) {
                const rows = setup.deals ?? []
                if (rows instanceof ApiError) return Promise.reject(rows)
                return Promise.resolve({ data: { data: rows, meta: { page: 1, size: 100, total: rows.length } } })
            }
            if (path === HISTORY || path === SALES) {
                const points = (path === HISTORY ? setup.history : setup.sales)?.[house] ?? []
                return points instanceof ApiError ? Promise.reject(points) : Promise.resolve({ data: { data: points } })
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
        const result = await mountApp(ItemView, { route: rulesetKey === null ? route : withRuleset(route, rulesetKey) })
        await flushPromises()
        return result
    }

    return { respond, callsTo, mountItem }
}
