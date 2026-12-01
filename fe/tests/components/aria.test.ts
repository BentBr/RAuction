import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import FactionToggle from '@/components/common/FactionToggle.vue'
import ItemsView from '@/views/ItemsView.vue'

import { rulesetItem } from '../helpers/fixtures'
import { itemPage, THREE } from '../helpers/itemPage'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

describe('named groups of toggle buttons', () => {
    it('exposes the faction toggle as a group with its label', async () => {
        const { wrapper } = await mountApp(FactionToggle, {
            props: { faction: 'alliance', available: ['alliance', 'horde'], label: 'Auction house', allLabel: 'All' },
        })
        const group = wrapper.get('[role="group"]')
        expect(group.attributes('aria-label')).toBe('Auction house')
        expect(group.findAll('button')).toHaveLength(4)
    })

    it('exposes the range and the price toggles of the item page as labelled groups', async () => {
        const { respond, mountItem } = itemPage(get)
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const names = wrapper.findAll('[role="group"]').map((group) => group.attributes('aria-label'))
        expect(names).toEqual(expect.arrayContaining(['Time range', 'Price shown', 'Auction house']))
    })
})

describe('sortable column headers', () => {
    it('puts aria-sort on the header cell and not on the button inside it', async () => {
        get.mockImplementation(() =>
            Promise.resolve({
                data: { data: [rulesetItem(1, { alliance: 5 })], meta: { page: 1, size: 50, total: 1 } },
            }),
        )
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper } = await mountApp(ItemsView, { route: '/items?sort=spread&desc=true&ruleset=pvp' })
        await flushPromises()
        const sorted = wrapper.findAll('thead th[aria-sort]')
        expect(sorted).toHaveLength(1)
        expect(sorted[0]?.attributes('aria-sort')).toBe('descending')
        expect(sorted[0]?.text()).toContain('Spread')
        expect(wrapper.findAll('thead button[aria-sort]')).toHaveLength(0)
    })
})
