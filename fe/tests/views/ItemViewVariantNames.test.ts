import { beforeEach, describe, expect, it, vi } from 'vitest'

import { usePageTitleStore } from '@/stores/pageTitle'

import { factionDetail, rulesetItemDetail, variant } from '../helpers/fixtures'
import { HORDE, itemPage } from '../helpers/itemPage'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, mountItem } = itemPage(get)

const MONKEY = { name: 'of the Monkey', stats: ['agility', 'stamina'], level: 16 }
const BEAR = { name: 'of the Bear', stats: ['stamina'], level: 10 }
const LEVEL_ONLY = { name: null, stats: [], level: 25 }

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

    it('offers a search field only for more than ten variants, titled by name and level', async () => {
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
        // Vuetify filters the options by their title, which holds the name and the level.
        expect(search.props('filterKeys')).toEqual(['title'])
        const titles = (search.props('items') as { title: string }[]).map((option) => option.title)
        expect(titles.filter((title) => title.toLowerCase().includes('whale'))).toEqual(['of the Whale · level 14'])
        expect(titles.filter((title) => title.includes('level 19'))).toEqual(['of the Bear · level 19'])
    })
})
