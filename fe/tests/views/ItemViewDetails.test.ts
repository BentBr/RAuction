import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { ItemVariant } from '@/api/types'

import { factionDetail, itemTooltip, rulesetItemDetail, tooltipParts, variant } from '../helpers/fixtures'
import { HORDE, itemPage, THREE, TOOLTIP } from '../helpers/itemPage'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)

const MONKEY: ItemVariant['variant_label'] = { name: 'of the Monkey', stats: ['agility', 'stamina'], level: 16 }
const BOOTS = rulesetItemDetail(
    42,
    {
        alliance: factionDetail(500, [variant('', 900), variant('b:3', 500, MONKEY)]),
        horde: factionDetail(700, [variant('b:3', 700, MONKEY)], { house_id: HORDE }),
    },
    { name: 'Bandit Boots', quality: 'UNCOMMON' },
)
const BOOTS_TOOLTIP = itemTooltip(42, {
    name: 'Bandit Boots',
    quality: 'UNCOMMON',
    level: 20,
    tooltip: tooltipParts({ slot: 'Feet', item_type: 'Leather', armor: '53 Armor', sell_price: 547 }),
})

const panel = (wrapper: Awaited<ReturnType<typeof mountItem>>['wrapper']) => wrapper.get('.item-details')

describe('ItemView item details', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows the tooltip of the item inline, without any hover, once the item is known', async () => {
        respond({
            item: THREE,
            tooltip: itemTooltip(42, { name: 'Thunderfury', tooltip: tooltipParts({ slot: 'One-Hand' }) }),
        })
        const { wrapper } = await mountItem()
        await vi.waitFor(() => {
            expect(panel(wrapper).text()).toContain('One-Hand')
        })
        expect(panel(wrapper).get('h2').text()).toBe('Item details')
        // The spacing under the heading comes from its row, as under the other section headings (8px), not from the heading's own margin.
        expect(panel(wrapper).get('h2').classes()).toContain('mb-0')
        expect(panel(wrapper).get('h2').element.parentElement?.classList.contains('mb-2')).toBe(true)
        expect(callsTo(TOOLTIP)).toHaveLength(1)
        expect(callsTo(TOOLTIP)[0]?.params.path).toEqual({ item_id: 42 })
    })

    it('follows the selected variant: its name and random enchantment stats, without another request', async () => {
        respond({ item: BOOTS, tooltip: BOOTS_TOOLTIP })
        const { wrapper, router } = await mountItem('/items/42?variant=b%3A3')
        await vi.waitFor(() => {
            expect(panel(wrapper).get('.tooltip__name').text()).toBe('Bandit Boots of the Monkey')
        })
        expect(panel(wrapper).get('.tooltip__enchant').text()).toBe('Random enchantment: Agility, Stamina')

        await router.replace({ query: { ...router.currentRoute.value.query, variant: '' } })
        await vi.waitFor(() => {
            expect(panel(wrapper).get('.tooltip__name').text()).toBe('Bandit Boots')
        })
        expect(panel(wrapper).find('.tooltip__enchant').exists()).toBe(false)
        expect(pageQuery(router)).toEqual({ variant: '' })
        expect(callsTo(TOOLTIP)).toHaveLength(1)
    })

    it('says that details are missing for an item without a stored tooltip', async () => {
        respond({
            item: THREE,
            tooltip: itemTooltip(42, { name: 'Thunderfury', level: 80, tooltip: null, fetched_at: null }),
        })
        const { wrapper } = await mountItem()
        await vi.waitFor(() => {
            expect(panel(wrapper).text()).toContain('Details are not available for this item yet.')
        })
    })

    it('shows a short message when the tooltip cannot be loaded and keeps the page', async () => {
        respond({ item: THREE, tooltip: new ApiError(500, { code: 'internal', message: 'boom' }) })
        const { wrapper } = await mountItem()
        await vi.waitFor(() => {
            expect(panel(wrapper).text()).toContain('Details could not be loaded.')
        })
        expect(wrapper.find('.v-alert').exists()).toBe(false)
        expect(wrapper.text()).toContain('Thunderfury')
    })

    it('shows no panel for an unknown item', async () => {
        respond({ item: new ApiError(404, { code: 'not_found', message: 'no such item' }) })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.item-details').exists()).toBe(false)
        expect(callsTo(TOOLTIP)).toHaveLength(0)
    })
})

describe('ItemView item details on a phone', () => {
    const originalWidth = window.innerWidth

    beforeEach(() => {
        get.mockReset()
        window.innerWidth = 390
    })
    afterEach(() => {
        window.innerWidth = originalWidth
    })

    it('keeps the panel collapsed, asks nothing for it, and opens it with a button', async () => {
        respond({ item: BOOTS, tooltip: BOOTS_TOOLTIP })
        const { wrapper } = await mountItem()
        await vi.waitFor(() => {
            expect(wrapper.find('.item-details').exists()).toBe(true)
        })
        const button = wrapper.get('.item-details__toggle')
        expect(button.text()).toBe('Show item details')
        expect(button.attributes('aria-expanded')).toBe('false')
        expect(wrapper.find('.tooltip-frame').exists()).toBe(false)
        expect(callsTo(TOOLTIP)).toHaveLength(0)

        await button.trigger('click')
        await vi.waitFor(() => {
            expect(panel(wrapper).text()).toContain('Feet')
        })
        expect(wrapper.get('.item-details__toggle').text()).toBe('Hide item details')
        expect(wrapper.get('.item-details__toggle').attributes('aria-expanded')).toBe('true')
        expect(callsTo(TOOLTIP)).toHaveLength(1)

        await wrapper.get('.item-details__toggle').trigger('click')
        expect(wrapper.find('.tooltip-frame').exists()).toBe(false)
    })
})

describe('ItemView item details on a desktop', () => {
    it('is open from the start and offers no toggle', async () => {
        get.mockReset()
        respond({ item: BOOTS, tooltip: BOOTS_TOOLTIP })
        const { wrapper } = await mountItem()
        await vi.waitFor(() => {
            expect(panel(wrapper).text()).toContain('Feet')
        })
        expect(wrapper.find('.item-details__toggle').exists()).toBe(false)
    })
})
