import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import type { Category, RulesetItem } from '@/api/types'
import { useRulesetStore } from '@/stores/ruleset'
import ItemsView from '@/views/ItemsView.vue'

import { rulesetItem } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const ITEMS = '/api/v1/rulesets/{key}/items'
const CATEGORIES: Category[] = [
    {
        id: 2,
        name: 'Weapon',
        subclasses: [
            { id: 1, name: 'Sword' },
            { id: 2, name: 'Axe' },
        ],
    },
    { id: 4, name: 'Armor', subclasses: [] },
]

function respond(items: RulesetItem[], total = items.length): void {
    get.mockImplementation((path: string) => {
        if (path === '/api/v1/categories') {
            return Promise.resolve({ data: { data: CATEGORIES, meta: { page: 1, size: 100, total: 2 } } })
        }
        return Promise.resolve({ data: { data: items, meta: { page: 1, size: 50, total } } })
    })
}

function itemCalls(): { params: { path: { key: string }; query: Record<string, unknown> } }[] {
    return get.mock.calls.filter(([path]) => path === ITEMS).map(([, options]) => options)
}

function lastQuery(): Record<string, unknown> {
    return itemCalls().at(-1)?.params.query ?? {}
}

async function mountItems(route = '/items', rulesetKey: string | null = 'pvp') {
    if (rulesetKey !== null) localStorage.setItem('rauction.ruleset', rulesetKey)
    const result = await mountApp(ItemsView, { route })
    await flushPromises()
    return result
}

describe('ItemsView', () => {
    beforeEach(() => {
        get.mockReset()
    })

    afterEach(() => {
        vi.useRealTimers()
    })

    it('lists the items of the selected ruleset with the three factions side by side', async () => {
        respond([
            rulesetItem(1, { alliance: 150000, horde: 90000, neutral: 120000 }, { name: 'Thunderfury' }),
            rulesetItem(2, { horde: 500 }, { name: 'Linen Cloth' }),
        ])
        const { wrapper } = await mountItems()
        expect(itemCalls()[0]?.params.path.key).toBe('pvp')
        expect(lastQuery()).toEqual({ listed_only: true, page: 1, size: 50 })
        const rows = wrapper.findAll('tbody tr')
        expect(rows).toHaveLength(2)
        const first = rows[0]?.text() ?? ''
        expect(first).toContain('Thunderfury')
        expect(first).toContain('15g 0s 0c')
        expect(first).toContain('9g 0s 0c')
        expect(first).toContain('12 listed · 3/day')
        expect(first).toContain('Horde')
        expect(first).toContain('6g 0s 0c')
        const second = rows[1]?.text() ?? ''
        expect(second).toContain('—')
        expect(second).toContain('5s 0c')
    })

    it('links the item name to the item page', async () => {
        respond([rulesetItem(7, { alliance: 100 })])
        const { wrapper } = await mountItems()
        expect(wrapper.get('tbody a').attributes('href')).toBe('/items/7')
    })

    it('emphasises the cheapest faction only when two list the item', async () => {
        respond([rulesetItem(1, { alliance: 500, horde: 300 }), rulesetItem(2, { horde: 300 })])
        const { wrapper } = await mountItems()
        const rows = wrapper.findAll('tbody tr')
        expect(rows[0]?.findAll('[data-best="true"]')).toHaveLength(1)
        expect(rows[1]?.findAll('[data-best="true"]')).toHaveLength(0)
    })

    it('shows a dash for the spread of an item one faction lists', async () => {
        respond([rulesetItem(2, { horde: 300 })])
        const { wrapper } = await mountItems()
        expect(wrapper.get('tbody tr').text()).toContain('—')
    })

    it('reads filters, sort and paging from the URL and sends them', async () => {
        respond([rulesetItem(1, { alliance: 100 })], 200)
        await mountItems(
            '/items?search=sword&class=2&subclass=1&quality=RARE&level_min=10&level_max=20&price_min=100&price_max=5000&listed_only=false&sort=spread&desc=true&page=2&size=25',
        )
        expect(lastQuery()).toEqual({
            search: 'sword',
            class: 2,
            subclass: 1,
            quality: 'RARE',
            level_min: 10,
            level_max: 20,
            price_min: 100,
            price_max: 5000,
            listed_only: false,
            sort: 'spread',
            desc: true,
            page: 2,
            size: 25,
        })
    })

    it('drops junk filters from the request', async () => {
        respond([])
        await mountItems('/items?class=abc&quality=MYTHIC&level_min=500&sort=bogus&page=-1')
        expect(lastQuery()).toEqual({ listed_only: true, page: 1, size: 50 })
    })

    it('says when nothing matches', async () => {
        respond([])
        const { wrapper } = await mountItems()
        expect(wrapper.text()).toContain('No items match the filters.')
    })

    it('says there are no rows on this page, not that nothing matches, for a page past the end', async () => {
        respond([], 120)
        const { wrapper } = await mountItems('/items?page=9')
        expect(wrapper.text()).toContain('No rows on this page.')
        expect(wrapper.text()).not.toContain('No items match the filters.')
    })

    it('asks to select a ruleset when none is selected', async () => {
        respond([])
        const { wrapper } = await mountItems('/items', null)
        expect(wrapper.text()).toContain('Select a ruleset')
        expect(itemCalls()).toHaveLength(0)
    })

    it('shows the error alert and keeps the filter inputs on a rejected request', async () => {
        get.mockImplementation((path: string) =>
            path === ITEMS
                ? Promise.reject(new ApiError(400, { code: 'invalid_parameter', message: 'bad' }))
                : Promise.resolve({ data: { data: CATEGORIES, meta: { page: 1, size: 100, total: 2 } } }),
        )
        const { wrapper } = await mountItems('/items?search=ab')
        expect(wrapper.text()).toContain('a parameter is out of range')
        expect((wrapper.get('input[type="search"]').element as HTMLInputElement).value).toBe('ab')
    })

    it('retries a failed request', async () => {
        let failures = 1
        respond([rulesetItem(1, { alliance: 100 })])
        const answer = get.getMockImplementation()
        get.mockImplementation((path: string, options: unknown) =>
            path === ITEMS && failures-- > 0
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : answer?.(path, options),
        )
        const { wrapper } = await mountItems()
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('[role="alert"] button').trigger('click')
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
    })

    it('keeps the rows on screen while paging', async () => {
        respond([rulesetItem(1, { alliance: 100 })], 120)
        const { wrapper } = await mountItems()
        get.mockReturnValue(new Promise(() => {}))
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(itemCalls()).toHaveLength(2)
        })
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('does not show the rows of the previous ruleset after switching, also while a page request is in flight', async () => {
        respond([rulesetItem(1, { alliance: 100 })], 120)
        const { wrapper, pinia } = await mountItems()
        get.mockReturnValue(new Promise(() => {}))
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(itemCalls()).toHaveLength(2)
        })
        expect(wrapper.findAll('tbody tr')).toHaveLength(1)
        useRulesetStore(pinia).setRuleset('normal')
        await vi.waitFor(() => {
            expect(itemCalls().at(-1)?.params.path.key).toBe('normal')
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it.each([
        ['a filter', { quality: 'RARE' }],
        ['the sort order', { sort: 'price' }],
    ])('shows the loading state, not the old rows, when %s changes', async (_name, query) => {
        respond([rulesetItem(1, { alliance: 100 })], 120)
        const { wrapper, router } = await mountItems()
        get.mockReturnValue(new Promise(() => {}))
        await router.replace({ query })
        await vi.waitFor(() => {
            expect(itemCalls()).toHaveLength(2)
        })
        await flushPromises()
        expect(wrapper.findAll('tbody tr')).toHaveLength(0)
    })
})

describe('ItemsView filters', () => {
    beforeEach(() => {
        get.mockReset()
        respond([rulesetItem(1, { alliance: 100 })], 120)
    })

    afterEach(() => {
        vi.useRealTimers()
    })

    it('debounces the search, trims it and resets the page', async () => {
        const { wrapper, router } = await mountItems('/items?page=3')
        vi.useFakeTimers()
        const input = wrapper.get('input[type="search"]')
        await input.setValue('  swo')
        await input.setValue('  sword  ')
        await vi.advanceTimersByTimeAsync(299)
        expect(router.currentRoute.value.query).toEqual({ page: '3' })
        await vi.advanceTimersByTimeAsync(2)
        expect(router.currentRoute.value.query).toEqual({ search: 'sword' })
        vi.useRealTimers()
        await flushPromises()
        expect(lastQuery()).toMatchObject({ search: 'sword', page: 1 })
    })

    it('clears the search with the clear control without an error and leaves no search in the URL', async () => {
        const { wrapper, router } = await mountItems('/items?search=sword')
        const input = wrapper.get('input[type="search"]')
        expect((input.element as HTMLInputElement).value).toBe('sword')
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        await wrapper.get('.v-field__clearable .v-icon').trigger('click')
        await vi.advanceTimersByTimeAsync(301)
        expect(router.currentRoute.value.query).toEqual({})
        expect((input.element as HTMLInputElement).value).toBe('')
    })

    it('takes the first value of a repeated search key', async () => {
        await mountItems('/items?search=sword&search=axe')
        expect(lastQuery()).toMatchObject({ search: 'sword' })
    })

    it('ignores a subclass the chosen class does not have once the classes are loaded', async () => {
        await mountItems('/items?class=2&subclass=99')
        expect(lastQuery()).toMatchObject({ class: 2 })
        expect(lastQuery()).not.toHaveProperty('subclass')
    })

    it('keeps a subclass the chosen class has', async () => {
        await mountItems('/items?class=2&subclass=1')
        expect(lastQuery()).toMatchObject({ class: 2, subclass: 1 })
    })

    it('limits the search text to 100 characters', async () => {
        const { wrapper } = await mountItems()
        expect(wrapper.get('input[type="search"]').attributes('maxlength')).toBe('100')
    })

    it('chooses a class, enables the subclass and clears it when the class changes', async () => {
        const { wrapper, router } = await mountItems('/items?class=2&subclass=1')
        expect(wrapper.text()).not.toContain('Select a class')
        const select = wrapper.findAllComponents({ name: 'VSelect' })
        select[0]?.vm.$emit('update:modelValue', 4)
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ class: '4' })
        })
        await flushPromises()
        expect(lastQuery()).toMatchObject({ class: 4 })
        expect(lastQuery()).not.toHaveProperty('subclass')
    })

    it('disables the subclass until a class is chosen', async () => {
        const { wrapper } = await mountItems()
        const selects = wrapper.findAllComponents({ name: 'VSelect' })
        expect(selects[1]?.props('disabled')).toBe(true)
        expect(selects[2]?.props('disabled')).toBeFalsy()
    })

    it('offers the subclasses of the chosen class', async () => {
        const { wrapper } = await mountItems('/items?class=2')
        const selects = wrapper.findAllComponents({ name: 'VSelect' })
        expect(selects[1]?.props('items')).toEqual([
            { title: 'Sword', value: 1 },
            { title: 'Axe', value: 2 },
        ])
    })

    it('writes the quality to the URL', async () => {
        const { wrapper, router } = await mountItems()
        wrapper.findAllComponents({ name: 'VSelect' })[2]?.vm.$emit('update:modelValue', 'EPIC')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ quality: 'EPIC' })
        })
    })

    it('writes the levels clamped after a pause in typing, and clears one', async () => {
        const { wrapper, router } = await mountItems()
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const [min, max] = wrapper.findAll('input[inputmode="numeric"]')
        await min?.setValue('5')
        await max?.setValue('5')
        await max?.setValue('500')
        await vi.advanceTimersByTimeAsync(299)
        expect(router.currentRoute.value.query).toEqual({})
        await vi.advanceTimersByTimeAsync(2)
        expect(router.currentRoute.value.query).toEqual({ level_min: '5', level_max: '100' })
        expect((max?.element as HTMLInputElement).value).toBe('100')
        await min?.setValue('')
        await vi.advanceTimersByTimeAsync(301)
        expect(router.currentRoute.value.query).toEqual({ level_max: '100' })
    })

    it('does not fire a request for every keystroke of a level', async () => {
        const { wrapper } = await mountItems()
        const before = itemCalls().length
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const [min] = wrapper.findAll('input[inputmode="numeric"]')
        await min?.setValue('1')
        await min?.setValue('12')
        await min?.setValue('120')
        expect(itemCalls()).toHaveLength(before)
        expect(wrapper.find('table').exists()).toBe(true)
    })

    it('drops a letter typed into a level at once', async () => {
        const { wrapper } = await mountItems('/items?level_min=30')
        const [min] = wrapper.findAll('input[inputmode="numeric"]')
        await min?.setValue('30x')
        await flushPromises()
        expect((min?.element as HTMLInputElement).value).toBe('30')
    })

    it('shows a field error and sends no request when the minimum level is above the maximum', async () => {
        const { wrapper } = await mountItems('/items?level_min=50&level_max=40')
        expect(wrapper.text()).toContain('The minimum level is above the maximum level.')
        expect(itemCalls()).toHaveLength(0)
        expect(wrapper.find('table').exists()).toBe(false)
    })

    it('shows a field error and sends no request when the minimum price is above the maximum', async () => {
        const { wrapper } = await mountItems('/items?price_min=500&price_max=100')
        expect(wrapper.text()).toContain('The minimum price is above the maximum price.')
        expect(itemCalls()).toHaveLength(0)
    })

    it('writes the prices as copper after a pause in typing', async () => {
        const { wrapper, router } = await mountItems()
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const inputs = wrapper.findAll('input[inputmode="numeric"]')
        await inputs[2]?.setValue('2')
        await vi.advanceTimersByTimeAsync(100)
        expect(router.currentRoute.value.query).toEqual({})
        await vi.advanceTimersByTimeAsync(201)
        expect(router.currentRoute.value.query).toEqual({ price_min: '20000' })
        await inputs[5]?.setValue('1')
        await inputs[6]?.setValue('50')
        await vi.advanceTimersByTimeAsync(301)
        expect(router.currentRoute.value.query).toEqual({ price_min: '20000', price_max: '15000' })
    })

    it('rejects a decimal price with an error instead of changing it', async () => {
        const { wrapper, router } = await mountItems()
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        await wrapper.findAll('input[inputmode="numeric"]')[2]?.setValue('1.5')
        await vi.advanceTimersByTimeAsync(301)
        expect(wrapper.text()).toContain('Enter whole numbers only.')
        expect(router.currentRoute.value.query).toEqual({})
    })

    it('shows listed only on and writes it off to the URL', async () => {
        const { wrapper, router } = await mountItems()
        const toggle = wrapper.get('input[type="checkbox"]')
        expect((toggle.element as HTMLInputElement).checked).toBe(true)
        await toggle.setValue(false)
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ listed_only: 'false' })
        })
    })

    it('shows the reset button only when a filter is set and resets filters and page but keeps the sort', async () => {
        const { wrapper, router } = await mountItems()
        expect(wrapper.text()).not.toContain('Reset filters')
        await router.replace({ query: { search: 'x', quality: 'RARE', page: '2', sort: 'price', size: '25' } })
        await flushPromises()
        const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset filters')
        await reset?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ sort: 'price', size: '25' })
        })
        expect((wrapper.get('input[type="search"]').element as HTMLInputElement).value).toBe('')
    })

    it('shows the class list failure with a retry', async () => {
        get.mockImplementation((path: string) =>
            path === '/api/v1/categories'
                ? Promise.reject(new ApiError(503, { code: 'unavailable', message: 'down' }))
                : Promise.resolve({ data: { data: [], meta: { page: 1, size: 50, total: 0 } } }),
        )
        const { wrapper } = await mountItems()
        expect(wrapper.text()).toContain('The service is unavailable')
    })
})

describe('ItemsView table', () => {
    beforeEach(() => {
        get.mockReset()
        respond([rulesetItem(1, { alliance: 100 })], 120)
    })

    it('writes a sort to the URL and back to none', async () => {
        const { wrapper, router } = await mountItems()
        const header = wrapper.findAll('thead button').find((button) => button.text().includes('Spread'))
        await header?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ sort: 'spread' })
        })
        await flushPromises()
        expect(lastQuery()).toMatchObject({ sort: 'spread', desc: false })
        await wrapper
            .findAll('thead button')
            .find((button) => button.text().includes('Spread'))
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ sort: 'spread', desc: 'true' })
        })
        await wrapper
            .findAll('thead button')
            .find((button) => button.text().includes('Spread'))
            ?.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({})
        })
    })

    it('sorts the faction columns by their price', async () => {
        const { wrapper, router } = await mountItems()
        await wrapper
            .findAll('thead th')
            .find((th) => th.text().includes('Horde'))
            ?.get('button')
            .trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ sort: 'price_horde' })
        })
    })

    it('explains the spread and the estimated sales in text', async () => {
        const { wrapper } = await mountItems()
        expect(wrapper.text()).toContain('Difference between the highest and the lowest of the three lowest prices')
        expect(wrapper.text()).toContain('Estimated from listings that disappeared before they could expire')
    })

    it('names the cities of a faction column', async () => {
        const { wrapper } = await mountItems()
        expect(wrapper.text()).toContain('Stormwind, Ironforge, Darnassus')
    })

    it('writes the page size and starts at the first page', async () => {
        const { wrapper, router } = await mountItems('/items?page=3')
        wrapper.findComponent({ name: 'VDataTableServer' }).vm.$emit('update:itemsPerPage', 25)
        await vi.waitFor(() => {
            expect(router.currentRoute.value.query).toEqual({ size: '25' })
        })
    })
})
