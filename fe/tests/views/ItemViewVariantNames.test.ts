import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { ItemVariant } from '@/api/types'
import { usePageTitleStore } from '@/stores/pageTitle'

import { factionDetail, rulesetItemDetail, variant } from '../helpers/fixtures'
import { HORDE, itemPage } from '../helpers/itemPage'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, mountItem } = itemPage(get)

const MONKEY: ItemVariant['variant_label'] = { name: 'of the Monkey', stats: ['agility', 'stamina'], level: 16 }
const BEAR: ItemVariant['variant_label'] = { name: 'of the Bear', stats: ['stamina'], level: 10 }
const LEVEL_ONLY: ItemVariant['variant_label'] = { name: null, stats: [], level: 25 }

const named = rulesetItemDetail(
    42,
    {
        alliance: factionDetail(500, [
            variant('', 900),
            variant('b:3', 500, MONKEY),
            variant('b:1', 600, BEAR),
            variant('m:28=1', 700, LEVEL_ONLY),
            variant('b:99', 800),
        ]),
        horde: factionDetail(700, [variant('b:3', 700, MONKEY)], { house_id: HORDE }),
    },
    { name: 'Bandit Boots' },
)

const select = (wrapper: Awaited<ReturnType<typeof mountItem>>['wrapper']) =>
    wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } })

describe('ItemView variant names', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('reads each option by its label, the plain item first, then by name and level, bare keys last', async () => {
        respond({ item: named })
        const { wrapper } = await mountItem()
        expect(select(wrapper).props('items')).toEqual([
            { title: 'Standard', value: '' },
            { title: 'of the Bear (Stamina) · level 10', value: 'b:1' },
            { title: 'of the Monkey (Agility, Stamina) · level 16', value: 'b:3' },
            { title: 'Level 25', value: 'm:28=1' },
            { title: 'b:99', value: 'b:99' },
        ])
    })

    it('writes the raw key to the URL when a named variant is chosen', async () => {
        respond({ item: named })
        const { wrapper, router } = await mountItem()
        select(wrapper).vm.$emit('update:modelValue', 'b:3')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ variant: 'b:3' })
        })
    })

    it('names the chosen variant above the faction cards and in the document title', async () => {
        respond({ item: named })
        const { wrapper, pinia } = await mountItem('/items/42?variant=b%3A3')
        expect(wrapper.get('.faction-cards__variant').text()).toBe('of the Monkey (Agility, Stamina) · level 16')
        expect(usePageTitleStore(pinia).title).toBe('Bandit Boots of the Monkey')
    })

    it('titles the document with the item name alone for the plain item and for an unnamed variant', async () => {
        respond({ item: named })
        const plain = await mountItem()
        expect(plain.wrapper.get('.faction-cards__variant').text()).toBe('Standard')
        expect(usePageTitleStore(plain.pinia).title).toBe('Bandit Boots')
        const levelOnly = await mountItem('/items/42?variant=m%3A28%3D1')
        expect(usePageTitleStore(levelOnly.pinia).title).toBe('Bandit Boots')
    })

    it('offers a search field only for more than ten variants, filters the options by name and level', async () => {
        respond({ item: named })
        const few = await mountItem()
        expect(few.wrapper.findComponent({ name: 'VAutocomplete' }).exists()).toBe(false)
        few.wrapper.unmount()

        const many = rulesetItemDetail(
            42,
            {
                alliance: factionDetail(
                    100,
                    Array.from({ length: 11 }, (_, index) =>
                        variant(`b:${String(index)}`, 100 + index, {
                            name: index === 4 ? 'of the Whale' : 'of the Bear',
                            stats: [],
                            level: 10 + index,
                        }),
                    ),
                ),
            },
            { name: 'Bandit Boots' },
        )
        respond({ item: many })
        const { wrapper } = await mountItem()
        const search = wrapper.findComponent({ name: 'VAutocomplete', props: { label: 'Variant' } })
        expect(search.exists()).toBe(true)
        // Vuetify offers each option to the filter with the typed text; the options the filter accepts stay.
        const options = search.props('items') as { title: string; value: string }[]
        const customFilter = search.props('customFilter') as (
            value: string,
            query: string,
            item: { raw: { title: string } },
        ) => boolean
        const visible = (query: string) =>
            options.filter((option) => customFilter(option.value, query, { raw: option })).map((o) => o.title)
        expect(visible('')).toHaveLength(12)
        expect(visible('whale')).toEqual(['of the Whale · level 14'])
        expect(visible('level 19')).toEqual(['of the Bear · level 19'])
    })

    it('shows the raw key as a second line, and as a tooltip everywhere, where two keys read the same', async () => {
        const twin: ItemVariant['variant_label'] = { name: 'of the Whale', stats: ['spirit'], level: 14 }
        const item = rulesetItemDetail(
            42,
            {
                alliance: factionDetail(100, [
                    variant('', 900),
                    variant('b:7', 100, twin),
                    variant('b:8', 200, twin),
                    variant('b:3', 300, MONKEY),
                ]),
            },
            { name: 'Bandit Boots' },
        )
        respond({ item })
        const { wrapper } = await mountItem('/items/42?variant=b%3A8')
        expect(select(wrapper).props('items')).toEqual([
            { title: 'Standard', value: '' },
            { title: 'of the Monkey (Agility, Stamina) · level 16', value: 'b:3' },
            { title: 'of the Whale (Spirit) · level 14', value: 'b:7', subtitle: 'b:7' },
            { title: 'of the Whale (Spirit) · level 14', value: 'b:8', subtitle: 'b:8' },
        ])
        const chosen = wrapper.get('.variant-select__selection')
        expect(chosen.attributes('title')).toBe('b:8')
        expect(chosen.get('.variant-select__key').text()).toBe('b:8')
        await wrapper.get('.variant-select .v-field').trigger('mousedown')
        const rows = [...document.body.querySelectorAll('.v-overlay-container .v-list-item')]
        expect(rows.map((row) => row.querySelector('.v-list-item-subtitle')?.textContent)).toEqual([
            undefined,
            undefined,
            'b:7',
            'b:8',
        ])
        expect(rows.map((row) => row.querySelector('[title]')?.getAttribute('title'))).toEqual([
            undefined,
            'b:3',
            'b:7',
            'b:8',
        ])
    })

    it('keeps the variant out of the page outline', async () => {
        respond({ item: named })
        const { wrapper } = await mountItem('/items/42?variant=b%3A3')
        const headings = wrapper.findAll('h1, h2, h3')
        // The item name, then the item details, the price history with the units sold under it, and the listings.
        expect(headings.map((heading) => heading.element.tagName)).toEqual(['H1', 'H2', 'H2', 'H3', 'H2'])
        expect(headings.some((heading) => heading.text().includes('Monkey'))).toBe(false)
        expect(wrapper.get('.faction-cards__variant').element.tagName).toBe('P')
    })

    it('describes the field with the full text of the selected variant, and its key when shown', async () => {
        const twin: ItemVariant['variant_label'] = { name: 'of the Whale', stats: ['spirit'], level: 14 }
        const item = rulesetItemDetail(
            42,
            {
                alliance: factionDetail(100, [
                    variant('b:7', 100, twin),
                    variant('b:8', 200, twin),
                    variant('b:3', 300, MONKEY),
                ]),
            },
            { name: 'Bandit Boots' },
        )
        respond({ item })
        const describedBy = (wrapper: Awaited<ReturnType<typeof mountItem>>['wrapper']) => {
            const id = wrapper.get('[role="combobox"]').attributes('aria-describedby') ?? ''
            return wrapper.find(`[id="${id}"]`).text()
        }
        const plain = await mountItem('/items/42?variant=b%3A3')
        expect(describedBy(plain.wrapper)).toBe('of the Monkey (Agility, Stamina) · level 16')
        const twins = await mountItem('/items/42?variant=b%3A8')
        expect(describedBy(twins.wrapper)).toBe('of the Whale (Spirit) · level 14 · b:8')
    })
})
