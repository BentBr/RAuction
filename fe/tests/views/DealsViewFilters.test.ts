import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { lastDealQuery, dealCalls as dealCallsOf, mountDealsPage, respondDeals } from '../helpers/dealsPage'
import { rulesetDeal } from '../helpers/fixtures'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const lastQuery = () => lastDealQuery(get)
const dealCalls = () => dealCallsOf(get)

type Page = Awaited<ReturnType<typeof mountDealsPage>>['wrapper']
const selects = (wrapper: Page) => wrapper.findAllComponents({ name: 'VSelect' })
/** The nine inputs of the three amount fields: lowest price, highest price, investment, each gold, silver, copper. */
const amountInputs = (wrapper: Page) => wrapper.findAll('.copper-input__input')
const textInputs = (wrapper: Page) => wrapper.findAll('.deal-settings .v-text-field input')

describe('DealsView category and limits', () => {
    beforeEach(() => {
        get.mockReset()
        respondDeals(get, [rulesetDeal(1)])
    })

    afterEach(() => {
        vi.useRealTimers()
    })

    describe('category', () => {
        it('offers the classes and sends nothing without a choice', async () => {
            const { wrapper } = await mountDealsPage()
            expect(selects(wrapper)[0]?.props('items')).toEqual([
                { title: 'Weapon', value: 2 },
                { title: 'Armor', value: 4 },
            ])
            expect(lastQuery()).toEqual({ page: 1, size: 50 })
        })

        it('sends the class and subclass of the URL, and offers the subclasses of the class', async () => {
            const { wrapper } = await mountDealsPage('/deals?class=2&subclass=1')
            expect(lastQuery()).toEqual({ class: 2, subclass: 1, page: 1, size: 50 })
            expect(selects(wrapper)[1]?.props('items')).toEqual([
                { title: 'Sword', value: 1 },
                { title: 'Axe', value: 2 },
            ])
        })

        it('disables the subclass until a class is chosen', async () => {
            const { wrapper } = await mountDealsPage()
            expect(selects(wrapper)[1]?.props('disabled')).toBe(true)
            const chosen = (await mountDealsPage('/deals?class=2')).wrapper
            expect(selects(chosen)[1]?.props('disabled')).toBeFalsy()
        })

        it('ignores a subclass without a class and one the class does not have', async () => {
            await mountDealsPage('/deals?subclass=1')
            expect(lastQuery()).toEqual({ page: 1, size: 50 })
            await mountDealsPage('/deals?class=2&subclass=99')
            expect(lastQuery()).toEqual({ class: 2, page: 1, size: 50 })
        })

        it('ignores a junk class', async () => {
            await mountDealsPage('/deals?class=abc&subclass=1')
            expect(lastQuery()).toEqual({ page: 1, size: 50 })
        })

        it('writes a chosen class, starts at the first page and clears the subclass when the class changes', async () => {
            const { wrapper, router } = await mountDealsPage('/deals?class=2&subclass=1&page=2')
            selects(wrapper)[0]?.vm.$emit('update:modelValue', 4)
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({ class: '4' })
            })
            await flushPromises()
            expect(lastQuery()).toEqual({ class: 4, page: 1, size: 50 })
        })

        it('writes a chosen subclass and clears both with the clear buttons', async () => {
            const { wrapper, router } = await mountDealsPage('/deals?class=2')
            selects(wrapper)[1]?.vm.$emit('update:modelValue', 2)
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({ class: '2', subclass: '2' })
            })
            selects(wrapper)[1]?.vm.$emit('update:modelValue', null)
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({ class: '2' })
            })
            selects(wrapper)[0]?.vm.$emit('update:modelValue', null)
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({})
            })
        })

        it('keeps the faction and the category when the settings are reset', async () => {
            const { wrapper, router } = await mountDealsPage('/deals?faction=horde&class=2&subclass=1&min_sold=30')
            const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
            await reset?.trigger('click')
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({ faction: 'horde', class: '2', subclass: '1' })
            })
        })
    })

    describe('maximum sold per day', () => {
        it('has the third text field, says there is no limit and sends the URL value', async () => {
            const { wrapper } = await mountDealsPage('/deals?max_sold=80')
            expect(textInputs(wrapper)[2]?.attributes('placeholder')).toBe('No limit')
            expect(lastQuery()).toEqual({ max_sold_per_day: 80, page: 1, size: 50 })
        })

        it('writes what is typed after a pause and clears it when emptied', async () => {
            const { wrapper, router } = await mountDealsPage('/deals?page=3')
            vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
            await textInputs(wrapper)[2]?.setValue('90')
            await vi.advanceTimersByTimeAsync(301)
            expect(pageQuery(router)).toEqual({ max_sold: '90' })
            await textInputs(wrapper)[2]?.setValue('')
            await vi.advanceTimersByTimeAsync(301)
            expect(pageQuery(router)).toEqual({})
        })

        it('shows an error and sends no request when it is below the default minimum', async () => {
            const { wrapper } = await mountDealsPage('/deals?max_sold=19')
            expect(wrapper.text()).toContain('Must not be below the minimum sold per day.')
            expect(dealCalls()).toHaveLength(0)
            expect(wrapper.text()).toContain('Fix the settings to see suggested buys.')
        })

        it('compares with the typed minimum instead of the default', async () => {
            const { wrapper } = await mountDealsPage('/deals?min_sold=5&max_sold=19')
            expect(wrapper.text()).not.toContain('Must not be below the minimum sold per day.')
            expect(lastQuery()).toEqual({ min_sold_per_day: 5, max_sold_per_day: 19, page: 1, size: 50 })
            const wrong = (await mountDealsPage('/deals?min_sold=30&max_sold=29')).wrapper
            expect(wrong.text()).toContain('Must not be below the minimum sold per day.')
        })

        it('treats a value above the range as out of range', async () => {
            const { wrapper } = await mountDealsPage('/deals?max_sold=1000001')
            expect(wrapper.text()).toContain('Enter a whole number from 0 to 1000000.')
            expect(dealCalls()).toHaveLength(0)
        })
    })

    describe('price per item and investment', () => {
        it('shows the amounts of the URL as gold, silver and copper and sends them in copper', async () => {
            const { wrapper } = await mountDealsPage('/deals?price_min=12345&price_max=250000&max_cost=1000000')
            const values = amountInputs(wrapper).map((input) => (input.element as HTMLInputElement).value)
            expect(values).toEqual(['1', '23', '45', '25', '', '', '100', '', ''])
            expect(lastQuery()).toEqual({
                price_min: 12345,
                price_max: 250000,
                max_cost: 1000000,
                page: 1,
                size: 50,
            })
        })

        it('groups the price fields and labels the investment', async () => {
            const { wrapper } = await mountDealsPage()
            expect(wrapper.text()).toContain('Price per item')
            expect(wrapper.text()).toContain('Maximum investment')
            expect(wrapper.find('[role="group"][aria-label="Lowest price per item"]').exists()).toBe(true)
            expect(wrapper.find('[role="group"][aria-label="Highest price per item"]').exists()).toBe(true)
        })

        it('keeps the price fields one named group whose fields carry the group name in their own label', async () => {
            const { wrapper } = await mountDealsPage()
            const group = wrapper.get('fieldset.deal-settings__price')
            // The group is named for assistive technology only: a visible legend would push its fields out of the row.
            expect(group.get('legend').text()).toBe('Price per item')
            expect(group.get('legend').classes()).toContain('visually-hidden')
            const amounts = group.findAll('[role="group"]')
            expect(amounts.map((amount) => amount.attributes('aria-label'))).toEqual([
                'Lowest price per item',
                'Highest price per item',
            ])
            expect(amounts.map((amount) => amount.get('label.v-field-label').text())).toEqual([
                'Price per item from',
                'Price per item to',
            ])
            expect(
                wrapper
                    .get('[role="group"][aria-label="Maximum investment"]')
                    .element.closest('fieldset.deal-settings__price'),
            ).toBeNull()
        })

        it('keeps the reset button in the grid of the fields', async () => {
            const { wrapper } = await mountDealsPage()
            const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
            expect(reset?.classes()).toContain('deal-settings__reset')
            expect(reset?.element.parentElement?.classList.contains('deal-settings')).toBe(true)
        })

        it('writes the amounts as copper after a pause in typing and clears one', async () => {
            const { wrapper, router } = await mountDealsPage('/deals?page=2')
            vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
            await amountInputs(wrapper)[0]?.setValue('2')
            await amountInputs(wrapper)[5]?.setValue('50')
            await amountInputs(wrapper)[6]?.setValue('1')
            await vi.advanceTimersByTimeAsync(100)
            expect(pageQuery(router)).toEqual({ page: '2' })
            await vi.advanceTimersByTimeAsync(301)
            expect(pageQuery(router)).toEqual({ price_min: '20000', price_max: '50', max_cost: '10000' })
            await amountInputs(wrapper)[0]?.setValue('')
            await vi.advanceTimersByTimeAsync(301)
            expect(pageQuery(router)).toEqual({ price_max: '50', max_cost: '10000' })
        })

        it('shows an error and sends no request when the highest price is below the lowest', async () => {
            const { wrapper } = await mountDealsPage('/deals?price_min=500&price_max=100')
            expect(wrapper.text()).toContain('The highest price must not be below the lowest price.')
            expect(dealCalls()).toHaveLength(0)
        })

        it('accepts equal prices and a price of zero', async () => {
            await mountDealsPage('/deals?price_min=0&price_max=0')
            expect(lastQuery()).toEqual({ price_min: 0, price_max: 0, page: 1, size: 50 })
        })

        it('shows an error and sends no request for an investment of zero or junk', async () => {
            const zero = await mountDealsPage('/deals?max_cost=0')
            expect(zero.wrapper.text()).toContain('Enter an amount from 1 to 999,999,999,999,999 copper.')
            expect(dealCalls()).toHaveLength(0)
            const junk = await mountDealsPage('/deals?price_min=abc')
            expect(junk.wrapper.text()).toContain('Enter an amount from 0 to 999,999,999,999,999 copper.')
            expect(dealCalls()).toHaveLength(0)
        })
    })

    describe('reset and summary', () => {
        it('resets the new settings together with the others and keeps the faction and size', async () => {
            const { wrapper, router } = await mountDealsPage(
                '/deals?faction=horde&size=25&max_sold=90&price_min=100&price_max=900&max_cost=5000&min_days=2&page=2',
            )
            const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
            await reset?.trigger('click')
            await vi.waitFor(() => {
                expect(pageQuery(router)).toEqual({ faction: 'horde', size: '25' })
            })
            await flushPromises()
            expect(lastQuery()).toEqual({ faction: 'horde', page: 1, size: 25 })
            expect(amountInputs(wrapper).every((input) => (input.element as HTMLInputElement).value === '')).toBe(true)
        })

        it('enables the reset button when only a new setting is set', async () => {
            const { wrapper } = await mountDealsPage('/deals?max_cost=5000')
            const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset to defaults')
            expect(reset?.classes()).not.toContain('v-btn--disabled')
        })

        it('adds the limits to the collapsed summary once set, the amounts as money, emphasised', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage(
                '/deals?max_sold=90&price_min=12345&price_max=250000&max_cost=1000000',
            )
            expect(wrapper.get('.deal-summary').text()).toBe(
                'Discount ≥ 25 % · Sold/day ≥ 20 · Sold/day ≤ 90 · Share ≤ 20 % · Look-back 14 days · Min. 5 days · Price ≥ 1g 23s 45c · Price ≤ 25g 0s 0c · Investment ≤ 100g 0s 0c',
            )
            expect(wrapper.findAll('.deal-summary__set').map((part) => part.text())).toEqual([
                'Sold/day ≤ 90',
                'Price ≥ 1g 23s 45c',
                'Price ≤ 25g 0s 0c',
                'Investment ≤ 100g 0s 0c',
            ])
        })

        it('leaves the limits out of the summary while none is set', async () => {
            localStorage.setItem('rauction.dealSettingsCollapsed', 'true')
            const { wrapper } = await mountDealsPage()
            expect(wrapper.get('.deal-summary').text()).not.toMatch(/Price|Investment|≤ \d+ (?!%)/)
        })
    })

    describe('empty list', () => {
        it('keeps the history hint without a filter or setting', async () => {
            respondDeals(get, [])
            const { wrapper } = await mountDealsPage()
            expect(wrapper.text()).toContain('Prices need a few days of history first.')
        })

        it.each(['/deals?faction=horde', '/deals?class=2', '/deals?max_cost=5000', '/deals?min_sold=30'])(
            'says that nothing matches the filters for %s',
            async (route) => {
                respondDeals(get, [])
                const { wrapper } = await mountDealsPage(route)
                expect(wrapper.text()).toContain('No suggested buys match these filters.')
                expect(wrapper.text()).not.toContain('Prices need a few days of history first.')
            },
        )
    })

    describe('quantity reduced by the investment cap', () => {
        it('marks a capped deal with a note and leaves the others alone', async () => {
            respondDeals(get, [rulesetDeal(1, { capped_by_cost: true }), rulesetDeal(2)])
            const { wrapper } = await mountDealsPage('/deals?max_cost=5000')
            const rows = wrapper.findAll('tbody tr')
            const note = rows[0]?.find('.deal-capped')
            expect(note?.exists()).toBe(true)
            expect(note?.attributes('role')).toBe('img')
            expect(note?.attributes('aria-label')).toBe('Quantity reduced to fit the maximum investment')
            expect(rows[1]?.find('.deal-capped').exists()).toBe(false)
        })

        it('shows no note when no deal was capped', async () => {
            const { wrapper } = await mountDealsPage()
            expect(wrapper.find('.deal-capped').exists()).toBe(false)
        })
    })
})
