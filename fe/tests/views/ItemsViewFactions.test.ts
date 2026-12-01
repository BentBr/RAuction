import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { rulesetItem } from '../helpers/fixtures'
import { lastItemQuery, mountItemsPage, respondItems } from '../helpers/itemsList'
import { pageQuery } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const ROW = rulesetItem(1, { alliance: 150000, horde: 90000, neutral: 120000 }, { name: 'Thunderfury' })

function has(columns: string[], name: string): boolean {
    return columns.some((column) => column.startsWith(name))
}

function headers(wrapper: Awaited<ReturnType<typeof mountItemsPage>>['wrapper']): string[] {
    return wrapper.findAll('thead th').map((th) => th.text().replace(/\s+/g, ' ').trim())
}

function toggle(wrapper: Awaited<ReturnType<typeof mountItemsPage>>['wrapper'], name: string) {
    const button = wrapper.findAll('.faction-multi button').find((candidate) => candidate.text() === name)
    if (button === undefined) throw new Error(`no ${name} toggle`)
    return button
}

describe('ItemsView faction selection', () => {
    beforeEach(() => {
        get.mockReset()
        respondItems(get, [ROW], 120)
    })

    it('has all three houses selected by default and sends no factions', async () => {
        const { wrapper } = await mountItemsPage()
        const pressed = wrapper.findAll('.faction-multi button').map((button) => button.attributes('aria-pressed'))
        expect(pressed).toEqual(['true', 'true', 'true'])
        expect(lastItemQuery(get)).not.toHaveProperty('factions')
        const columns = headers(wrapper)
        for (const name of ['Alliance', 'Horde', 'Blackwater', 'Lowest', 'Spread', 'Listed']) {
            expect(has(columns, name), name).toBe(true)
        }
    })

    it('writes a narrowed selection to the URL, sends it and resets the page', async () => {
        const { wrapper, router } = await mountItemsPage('/items?page=2')
        await toggle(wrapper, 'Alliance').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ factions: 'horde,neutral' })
        })
        await flushPromises()
        expect(lastItemQuery(get)).toMatchObject({ factions: 'horde,neutral', page: 1 })
    })

    it('drops the key from the URL when all three are selected again', async () => {
        const { wrapper, router } = await mountItemsPage('/items?factions=horde')
        await toggle(wrapper, 'Alliance').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ factions: 'alliance,horde' })
        })
        await toggle(wrapper, 'Blackwater').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({})
        })
    })

    it('shows only the selected houses as columns and sums listed and sold over them', async () => {
        const { wrapper } = await mountItemsPage('/items?factions=horde,neutral')
        const columns = headers(wrapper)
        expect(has(columns, 'Horde')).toBe(true)
        expect(has(columns, 'Blackwater')).toBe(true)
        expect(has(columns, 'Alliance')).toBe(false)
        expect(has(columns, 'Spread')).toBe(true)
        const cells = wrapper.findAll('tbody tr')[0]?.findAll('td') ?? []
        expect(cells).toHaveLength(7)
        expect(cells[1]?.text()).toContain('9g 0s 0c')
        expect(cells[2]?.text()).toContain('12g 0s 0c')
        expect(cells[5]?.text()).toBe('24')
        expect(cells[6]?.text()).toMatch(/^6/)
        expect(wrapper.get('tbody tr').text()).not.toContain('15g 0s 0c')
    })

    it('hides spread and the cheapest-at badges with one house and shows that house price as the lowest', async () => {
        respondItems(get, [ROW])
        get.mockImplementation((path: string) =>
            Promise.resolve({
                data:
                    path === '/api/v1/categories'
                        ? { data: [], meta: { page: 1, size: 100, total: 0 } }
                        : {
                              data: [{ ...ROW, lowest_price: 90000, spread: null }],
                              meta: { page: 1, size: 50, total: 1 },
                          },
            }),
        )
        const { wrapper } = await mountItemsPage('/items?factions=horde')
        expect(has(headers(wrapper), 'Spread')).toBe(false)
        expect(has(headers(wrapper), 'Alliance')).toBe(false)
        expect(wrapper.find('.lowest-price__badges').exists()).toBe(false)
        expect(wrapper.get('.lowest-price__price').text()).toBe('9g 0s 0c')
        expect(wrapper.find('[data-best="true"]').exists()).toBe(false)
        const cells = wrapper.findAll('tbody tr')[0]?.findAll('td') ?? []
        expect(cells).toHaveLength(5)
        expect(cells[3]?.text()).toBe('12')
        expect(cells[4]?.text()).toMatch(/^3/)
    })

    it('falls back to the default sort for a hidden house price', async () => {
        const { wrapper } = await mountItemsPage('/items?factions=horde&sort=price_alliance&desc=true')
        expect(lastItemQuery(get)).not.toHaveProperty('sort')
        expect(wrapper.find('thead [aria-sort="ascending"], thead [aria-sort="descending"]').exists()).toBe(false)
    })

    it('keeps the selection through other filters and paging, and Reset filters clears it', async () => {
        const { wrapper, router } = await mountItemsPage('/items?factions=horde&quality=RARE')
        expect(wrapper.text()).toContain('Reset filters')
        await wrapper.get('button[aria-label="Next page"]').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toMatchObject({ factions: 'horde', quality: 'RARE', page: '2' })
        })
        const reset = wrapper.findAll('button').find((button) => button.text() === 'Reset filters')
        await reset?.trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({})
        })
    })

    it('offers Reset filters when only the selection differs from the default', async () => {
        const { wrapper } = await mountItemsPage('/items?factions=neutral')
        expect(wrapper.text()).toContain('Reset filters')
    })

    it('removes the sort from the URL when its house is deselected', async () => {
        const { wrapper, router } = await mountItemsPage('/items?sort=price_alliance&desc=true')
        await toggle(wrapper, 'Alliance').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ factions: 'horde,neutral' })
        })
        await flushPromises()
        expect(lastItemQuery(get)).not.toHaveProperty('sort')
    })

    it('removes the spread sort from the URL when only one house is left', async () => {
        const { wrapper, router } = await mountItemsPage('/items?factions=horde,neutral&sort=spread')
        await toggle(wrapper, 'Blackwater').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ factions: 'horde' })
        })
    })

    it('keeps a sort on a house that stays selected', async () => {
        const { wrapper, router } = await mountItemsPage('/items?sort=price_horde')
        await toggle(wrapper, 'Alliance').trigger('click')
        await vi.waitFor(() => {
            expect(pageQuery(router)).toEqual({ factions: 'horde,neutral', sort: 'price_horde' })
        })
    })

    it('opens the item page on the house when exactly one house is selected', async () => {
        const { wrapper } = await mountItemsPage('/items?factions=horde')
        expect(wrapper.get('tbody a').attributes('href')).toBe('/items/1?faction=horde&ruleset=pvp')
    })

    it('leaves the house to the item page when two or three houses are selected', async () => {
        const two = await mountItemsPage('/items?factions=horde,neutral')
        expect(two.wrapper.get('tbody a').attributes('href')).toBe('/items/1?ruleset=pvp')
        const three = await mountItemsPage('/items')
        expect(three.wrapper.get('tbody a').attributes('href')).toBe('/items/1?ruleset=pvp')
    })

    describe('in the card form of a narrow screen', () => {
        // Vuetify decides between the table and the card form with a media query on the minimum width.
        afterEach(() => {
            vi.restoreAllMocks()
        })

        function narrow(): void {
            vi.spyOn(window, 'matchMedia').mockImplementation(
                (media) =>
                    ({
                        matches: false,
                        media,
                        addEventListener: () => undefined,
                        removeEventListener: () => undefined,
                        addListener: () => undefined,
                        removeListener: () => undefined,
                    }) as unknown as MediaQueryList,
            )
        }

        function card(wrapper: Awaited<ReturnType<typeof mountItemsPage>>['wrapper']): string[] {
            return (
                wrapper
                    .findAll('tbody tr.v-data-table__tr--mobile')[0]
                    ?.findAll('.v-data-table__td-title')
                    .map((title) => title.text().replace(/\s+/g, ' ').trim()) ?? []
            )
        }

        it('shows a row per house and the spread with all three houses', async () => {
            narrow()
            const { wrapper } = await mountItemsPage()
            const titles = card(wrapper)
            expect(titles.length).toBeGreaterThan(0)
            for (const name of ['Alliance', 'Horde', 'Blackwater', 'Lowest', 'Spread', 'Listed']) {
                expect(has(titles, name), name).toBe(true)
            }
        })

        it('shows the selected house only, without spread or badges, with one house', async () => {
            narrow()
            const { wrapper } = await mountItemsPage('/items?factions=horde')
            const titles = card(wrapper)
            expect(has(titles, 'Horde')).toBe(true)
            expect(has(titles, 'Alliance')).toBe(false)
            expect(has(titles, 'Blackwater')).toBe(false)
            expect(has(titles, 'Spread')).toBe(false)
            expect(wrapper.find('.lowest-price__badges').exists()).toBe(false)
        })
    })
})
