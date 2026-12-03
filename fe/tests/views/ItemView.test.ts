import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import ItemView from '@/views/ItemView.vue'
import { mountApp, pageQuery, switchRuleset } from '../helpers/mount'
import { factionDetail, rulesetItemDetail, variant } from '../helpers/fixtures'
import { HISTORY, HORDE, ITEM, itemPage, LISTINGS, NEUTRAL, SALES, THREE } from '../helpers/itemPage'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))
vi.mock('vue-chartjs', async () => (await import('../helpers/itemPage')).chartStubs())

const { respond, callsTo, mountItem } = itemPage(get)

describe('ItemView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('shows the item name in its quality colour and as the document title', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const name = wrapper.get('h1')
        expect(name.text()).toBe('Thunderfury')
        expect(name.element.parentElement?.getAttribute('style')).toContain('--v-theme-quality-legendary')
        expect(callsTo(ITEM)[0]?.params.path).toEqual({ key: 'pvp', item_id: 42 })
    })

    it('compares the three factions and marks the cheapest', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        const cards = wrapper.findAll('[data-faction]')
        expect(cards.map((card) => card.attributes('data-faction'))).toEqual(['alliance', 'horde', 'neutral'])
        expect(cards[0]?.text()).toContain('15g 0s 0c')
        expect(cards[0]?.text()).toContain('12 units listed')
        expect(cards[0]?.text()).toContain('About 3 sold per day (estimated)')
        expect(cards.map((card) => card.text().includes('Cheapest'))).toEqual([false, true, false])
    })

    it('says a faction has no data or no listing, and marks no cheapest for a single lister', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(null, [variant('', null)], { house_id: null }),
            horde: factionDetail(5000, undefined, { house_id: HORDE }),
            neutral: factionDetail(null, [variant('', null)], { house_id: NEUTRAL }),
        })
        respond({ item })
        const { wrapper } = await mountItem()
        const cards = wrapper.findAll('[data-faction]')
        expect(cards[0]?.text()).toContain('No data for this auction house yet.')
        expect(cards[2]?.text()).toContain('Not listed')
        expect(wrapper.text()).not.toContain('Cheapest')
        // The prices and the sales are asked only of the houses that exist.
        for (const path of [HISTORY, SALES]) {
            expect(
                callsTo(path)
                    .map((call) => call.params.path['house_id'])
                    .sort(),
            ).toEqual([HORDE, NEUTRAL])
        }
    })

    it('shows the not known message with a link back for a 404', async () => {
        respond({ item: new ApiError(404, { code: 'not_found', message: 'item' }) })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('This item is not known in this ruleset.')
        expect(wrapper.get('a').attributes('href')).toBe('/items?ruleset=pvp')
        expect(callsTo(HISTORY)).toHaveLength(0)
    })

    it('links back to the list with the filters the user came from', async () => {
        respond({ item: new ApiError(404, { code: 'not_found', message: 'item' }) })
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(ItemView, {
            route: '/items?ruleset=pvp&factions=horde&quality=RARE&page=2',
        })
        await router.push('/items/42?ruleset=pvp&faction=horde')
        await flushPromises()
        expect(wrapper.get('a').attributes('href')).toBe('/items?ruleset=pvp&factions=horde&quality=RARE&page=2')
    })

    it('keeps the filters but not the page and factions of the list when the ruleset changed on the item page', async () => {
        respond({ item: new ApiError(404, { code: 'not_found', message: 'item' }) })
        localStorage.setItem('rauction.ruleset', 'pvp')
        const mounted = await mountApp(ItemView, { route: '/items?ruleset=pvp&quality=RARE&factions=horde&page=2' })
        const { wrapper, router } = mounted
        await router.push('/items/42?ruleset=pvp')
        await flushPromises()
        expect(wrapper.get('a').attributes('href')).toBe('/items?ruleset=pvp&quality=RARE&factions=horde&page=2')
        await switchRuleset(mounted, 'normal')
        await flushPromises()
        expect(wrapper.get('a').attributes('href')).toBe('/items?ruleset=normal&quality=RARE')
    })

    it('links back to the suggested buys with their search when the item was opened from there', async () => {
        respond({ item: THREE })
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper, router } = await mountApp(ItemView, {
            route: '/deals?ruleset=pvp&min_sold=50&faction=horde&page=3',
        })
        await router.push('/items/42?ruleset=pvp&faction=horde')
        await flushPromises()
        const back = wrapper.get('a.item-back')
        expect(back.text()).toBe('Back to the suggested buys')
        expect(back.attributes('href')).toBe('/deals?ruleset=pvp&min_sold=50&faction=horde&page=3')
    })

    it('links back to the list that was open last on an earlier visit', async () => {
        respond({ item: THREE })
        localStorage.setItem('rauction.ruleset', 'pvp')
        localStorage.setItem(
            'rauction.listSearch',
            JSON.stringify({ last: 'items', searches: { items: { ruleset: 'pvp', query: { search: 'grog' } } } }),
        )
        const { wrapper } = await mountItem()
        const back = wrapper.get('a.item-back')
        expect(back.text()).toBe('Back to the item list')
        expect(back.attributes('href')).toBe('/items?ruleset=pvp&search=grog')
    })

    it('shows the not known message for an id above the 32-bit range without asking the API', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem('/items/2147483648')
        expect(wrapper.text()).toContain('This item is not known in this ruleset.')
        expect(callsTo(ITEM)).toHaveLength(0)
    })

    it('shows other errors with a retry', async () => {
        get.mockRejectedValueOnce(new ApiError(503, { code: 'unavailable', message: 'down' }))
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.get('h1').text()).toBe('Thunderfury')
    })
})

describe('ItemView variants', () => {
    const withVariants = rulesetItemDetail(42, {
        alliance: factionDetail(500, [variant('', 900), variant('b:5', 500)]),
        horde: factionDetail(700, [variant('', 700)], { house_id: HORDE }),
        neutral: factionDetail(null, [variant('', null)], { house_id: NEUTRAL }),
    })

    beforeEach(() => {
        get.mockReset()
    })

    it('offers no variant choice for a single variant', async () => {
        respond({ item: THREE })
        const { wrapper } = await mountItem()
        expect(wrapper.find('.variant-select').exists()).toBe(false)
    })

    it('offers the union of the variants, the plain item as Standard, and opens on the plain item when it is listed', async () => {
        respond({ item: withVariants })
        const { wrapper } = await mountItem()
        const select = wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } })
        expect(select.props('items')).toEqual([
            { title: 'Standard', value: '' },
            { title: 'b:5', value: 'b:5' },
        ])
        expect(select.props('modelValue')).toBe('')
        expect(callsTo(HISTORY)[0]?.params.query).toEqual({ variant: '', range: 'week' })
        expect(callsTo(LISTINGS)[0]?.params.query).toMatchObject({ variant: '' })
    })

    it('opens on the cheapest listed variant when the plain item is listed nowhere', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(500, [variant('', null), variant('b:5', 500)]),
            horde: factionDetail(700, [variant('b:7', 700)], { house_id: HORDE }),
        })
        respond({ item })
        const { wrapper } = await mountItem()
        expect(wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } }).props('modelValue')).toBe('b:5')
        expect(callsTo(HISTORY)[0]?.params.query).toMatchObject({ variant: 'b:5' })
    })

    it('shows the chosen variant in the faction cards and marks the cheapest among those', async () => {
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(100, [variant('', 100), { ...variant('b:5', 1200), quantity: 7 }]),
            horde: factionDetail(300, [variant('', 300), { ...variant('b:5', 900), quantity: 2 }], { house_id: HORDE }),
            neutral: factionDetail(500, [variant('', 500)], { house_id: NEUTRAL }),
        })
        respond({ item })
        const { wrapper, router } = await mountItem('/items/42?variant=b%3A5')
        const cards = wrapper.findAll('[data-faction]')
        expect(cards[0]?.text()).toContain('12s 0c')
        expect(cards[0]?.text()).toContain('7 units listed')
        expect(cards[1]?.text()).toContain('9s 0c')
        expect(cards[2]?.text()).toContain('Not listed')
        expect(cards.map((card) => card.text().includes('Cheapest'))).toEqual([false, true, false])
        await router.replace({ query: { variant: '' } })
        await flushPromises()
        const plain = wrapper.findAll('[data-faction]')
        expect(plain[0]?.text()).toContain('1s 0c')
        expect(plain.map((card) => card.text().includes('Cheapest'))).toEqual([true, false, false])
    })

    it('shows the units and sales of a variant entry that has no price, and zeros only without the entry', async () => {
        const unpriced = { ...variant('b:5', null), quantity: 4, estimated_sold_per_day: 2 }
        const item = rulesetItemDetail(42, {
            alliance: factionDetail(100, [variant('', 100), { ...variant('b:5', 1200), quantity: 7 }]),
            horde: factionDetail(300, [variant('', 300), unpriced], { house_id: HORDE }),
            neutral: factionDetail(500, [variant('', 500)], { house_id: NEUTRAL }),
        })
        respond({ item })
        const { wrapper } = await mountItem('/items/42?variant=b%3A5')
        const [, horde, neutral] = wrapper.findAll('[data-faction]')
        expect(horde?.text()).toContain('Not listed')
        expect(horde?.text()).toContain('4 units listed')
        expect(horde?.text()).toContain('About 2 sold per day (estimated)')
        expect(neutral?.text()).toContain('Not listed')
        expect(neutral?.text()).toContain('0 units listed')
        expect(neutral?.text()).toContain('About 0 sold per day (estimated)')
    })

    it('writes variant and range of the next item when the same page instance shows it', async () => {
        respond({ item: withVariants })
        const { wrapper, router } = await mountItem('/items/1')
        await router.push('/items/2')
        await flushPromises()
        wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } }).vm.$emit('update:modelValue', 'b:5')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ variant: 'b:5' })
        })
        await wrapper.findAll('[aria-label="Time range"] button')[2]?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.fullPath).toBe('/items/2?ruleset=pvp&variant=b:5&range=all')
        })
    })

    it('applies the variant from the URL to the history and the listings', async () => {
        respond({ item: withVariants })
        await mountItem('/items/42?variant=b%3A5')
        expect(callsTo(HISTORY)[0]?.params.query).toEqual({ variant: 'b:5', range: 'week' })
        expect(callsTo(LISTINGS)[0]?.params.query).toMatchObject({ variant: 'b:5' })
    })

    it('ignores a variant the item does not have', async () => {
        respond({ item: withVariants })
        await mountItem('/items/42?variant=b%3A99')
        expect(callsTo(HISTORY)[0]?.params.query).toMatchObject({ variant: '' })
    })

    it('writes every chosen variant to the URL, also the default, and resets the page', async () => {
        respond({ item: withVariants })
        const { wrapper, router } = await mountItem('/items/42?page=3')
        const select = wrapper.findComponent({ name: 'VSelect', props: { label: 'Variant' } })
        select.vm.$emit('update:modelValue', 'b:5')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ variant: 'b:5' })
        })
        await flushPromises()
        expect(callsTo(HISTORY).at(-1)?.params.query).toMatchObject({ variant: 'b:5' })
        select.vm.$emit('update:modelValue', '')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ variant: '' })
        })
    })
})
