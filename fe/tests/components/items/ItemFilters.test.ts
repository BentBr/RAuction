import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import ItemFilters from '@/components/items/ItemFilters.vue'

import { mountApp } from '../../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const LABEL = '.v-label:not(.v-field-label--floating)'

async function mountFilters(route = '/items?ruleset=pvp') {
    get.mockResolvedValue({ data: { data: [], meta: { page: 1, size: 100, total: 0 } } })
    const result = await mountApp(ItemFilters, { route })
    await flushPromises()
    return result
}

describe('ItemFilters layout', () => {
    it('puts search, class, subclass and quality in the first row', async () => {
        const { wrapper } = await mountFilters()
        const labels = wrapper.findAll(`.item-filters__row--top ${LABEL}`).map((label) => label.text())
        expect(labels).toEqual(['Search by name', 'Class', 'Subclass', 'Quality'])
    })

    it('groups level and price as from and to under one name each', async () => {
        const { wrapper } = await mountFilters()
        const groups = wrapper.findAll('.item-filters__row--bottom fieldset.filter-group')
        expect(groups.map((group) => group.get('legend').text())).toEqual(['Level', 'Price'])
        expect(groups[0]?.findAll(LABEL).map((label) => label.text())).toEqual(['From', 'To'])
        expect(groups[1]?.findAll(LABEL).map((label) => label.text())).toEqual(['From', 'To'])
    })

    it('keeps full names for the amount fields and labels each unit as g, s and c in its colour', async () => {
        const { wrapper } = await mountFilters('/items?ruleset=pvp&price_min=123456')
        const inputs = wrapper.findAll('.copper-input input')
        expect(inputs.map((input) => input.attributes('aria-label'))).toEqual([
            'Price from: gold',
            'Price from: silver',
            'Price from: copper',
            'Price to: gold',
            'Price to: silver',
            'Price to: copper',
        ])
        const suffixes = wrapper.findAll('.copper-input__suffix')
        expect(suffixes.slice(0, 3).map((suffix) => suffix.text())).toEqual(['g', 's', 'c'])
        expect(suffixes.slice(0, 3).map((suffix) => suffix.classes())).toEqual([
            expect.arrayContaining(['copper-input__suffix--gold']),
            expect.arrayContaining(['copper-input__suffix--silver']),
            expect.arrayContaining(['copper-input__suffix--copper']),
        ])
    })

    it('shows the switch with the reset button only when a filter is set', async () => {
        const plain = await mountFilters()
        expect(plain.wrapper.get('.item-filters__actions').text()).toContain('Only listed items')
        expect(plain.wrapper.get('.item-filters__actions').text()).not.toContain('Reset filters')
        const filtered = await mountFilters('/items?ruleset=pvp&quality=EPIC')
        expect(filtered.wrapper.get('.item-filters__actions').text()).toContain('Reset filters')
    })

    it('puts the cursor in the first amount field when the box is clicked', async () => {
        const { wrapper } = await mountFilters()
        await wrapper.get('.copper-input .v-field').trigger('click')
        expect(document.activeElement).toBe(wrapper.get('.copper-input input').element)
    })
})
