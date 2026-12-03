import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'

import { factionDetail, rulesetDeal, rulesetItemDetail, variant } from '../helpers/fixtures'
import { DEALS, HORDE, itemPage, THREE } from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)

const HORDE_DEAL = rulesetDeal(42, {
    faction: 'horde',
    house_id: HORDE,
    buy_up_to: 1999,
    quantity: 43,
    cost: 84046,
    reference_price: 2600,
    suggested_price: 2067,
    net_price: 1964,
    deposit: null,
    expected_profit: 311,
    estimated_sold_per_day: 215,
})

function remember(query: Record<string, string>): void {
    localStorage.setItem(
        'rauction.listSearch',
        JSON.stringify({ last: 'deals', searches: { deals: { ruleset: 'pvp', query } } }),
    )
}

describe('ItemView suggested buys', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows the deal of each house with the figures of the suggested buys page', async () => {
        respond({ item: THREE, deals: [rulesetDeal(42), HORDE_DEAL] })
        const { wrapper } = await mountItem()
        const box = wrapper.get('.item-deals')
        expect(box.text()).toContain('Suggested buy')
        expect(box.findAll('thead th').map((cell) => cell.text())).toEqual([
            'House',
            'Buy up to',
            'Quantity',
            'Total cost',
            'Usual price (est. sales)',
            'Suggested price',
            'After cut',
            'Expected profit',
            'Deposit',
            'Sold/day (estimated)',
        ])
        const rows = box.findAll('tbody tr')
        expect(rows).toHaveLength(2)
        const horde = rows[1]?.findAll('td').map((cell) => cell.text().replace(/\s+/g, ' ')) ?? []
        expect(horde[0]).toContain('Horde')
        expect(horde.slice(1)).toEqual([
            '19s 99c',
            '43',
            '8g 40s 46c',
            '26s 0c',
            '20s 67c',
            '19s 64c',
            '3s 11c',
            '—',
            '215',
        ])
        const alliance = rows[0]?.findAll('td').map((cell) => cell.text().replace(/\s+/g, ' ')) ?? []
        expect(alliance[6]).toBe('90s 25c')
        expect(alliance[8]).toBe('2s 40c')
        // Every cell names its column, which a narrow screen shows before the value.
        expect(rows[1]?.findAll('td').map((cell) => cell.attributes('data-label'))).toEqual(
            box.findAll('thead th').map((cell) => cell.text()),
        )
    })

    it('asks for the deals of the item with the settings of the remembered deals search', async () => {
        remember({ min_days: '1', min_sold: '50', min_discount: '40', faction: 'horde', page: '3', class: '0' })
        respond({ item: THREE, deals: [HORDE_DEAL] })
        const { wrapper } = await mountItem()
        expect(callsTo(DEALS).map((call) => call.params.query)).toEqual([
            { min_discount_bps: 4000, min_sold_per_day: 50, min_days: 1, item_id: 42, size: 100 },
        ])
        expect(wrapper.get('.item-deals').text()).toContain('With the settings of your suggested buys search.')
    })

    it('asks with the server defaults when nothing is remembered or the remembered settings are not valid', async () => {
        respond({ item: THREE, deals: [HORDE_DEAL] })
        const first = await mountItem()
        expect(callsTo(DEALS).map((call) => call.params.query)).toEqual([{ item_id: 42, size: 100 }])
        expect(first.wrapper.get('.item-deals').text()).toContain('With the default settings of the suggested buys.')
        first.wrapper.unmount()
        get.mockClear()
        remember({ min_discount: '4000', min_sold: 'many' })
        await mountItem()
        expect(callsTo(DEALS).map((call) => call.params.query)).toEqual([{ item_id: 42, size: 100 }])
    })

    it('shows only the deals of the chosen variant', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(500, [variant('', 900), variant('b:5', 500)]),
            horde: factionDetail(700, [variant('', 700)], { house_id: HORDE }),
        })
        respond({ item, deals: [rulesetDeal(42, { variant: 'b:5', quantity: 7 }), { ...HORDE_DEAL, variant: '' }] })
        const { wrapper } = await mountItem('/items/42?variant=b%3A5')
        const rows = wrapper.get('.item-deals').findAll('tbody tr')
        expect(rows).toHaveLength(1)
        expect(rows[0]?.text()).toContain('Alliance')
    })

    it('shows the fees card with a row per faction, and the variant note only for an item with variants', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const fees = wrapper.get('.item-fees')
        expect(fees.findAll('tbody tr')).toHaveLength(3)
        expect(fees.get('tr[data-fees="horde"]').text()).toContain('9g 0s 0c')
        expect(fees.text()).not.toContain('cheapest of all variants')
        const several = rulesetItemDetail(42, {
            alliance: factionDetail(500, [variant('', 900), variant('b:5', 500)]),
            horde: factionDetail(700, [variant('', 700)], { house_id: HORDE }),
        })
        respond({ item: several })
        const second = await mountItem()
        expect(second.wrapper.get('.item-fees').text()).toContain('cheapest of all variants')
    })

    it.each([
        ['there is no suggested buy', []],
        ['the request fails', new ApiError(503, { code: 'unavailable', message: 'down' })],
    ])('shows no box when %s', async (_name, deals) => {
        respond({ item: THREE, deals })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.item-deals').exists()).toBe(false)
        expect(wrapper.get('h1').text()).toBe('Thunderfury')
    })
})
