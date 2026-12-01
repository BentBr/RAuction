import { flushPromises } from '@vue/test-utils'
import type { Mock } from 'vitest'

import type { Category, RulesetItem } from '@/api/types'
import ItemsView from '@/views/ItemsView.vue'

import { mountApp, withRuleset } from './mount'

export const ITEMS = '/api/v1/rulesets/{key}/items'
export const CATEGORIES: Category[] = [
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

/** Answer the categories and the item list of the mocked client. */
export function respondItems(get: Mock, items: RulesetItem[], total = items.length): void {
    get.mockImplementation((path: string) => {
        if (path === '/api/v1/categories') {
            return Promise.resolve({ data: { data: CATEGORIES, meta: { page: 1, size: 100, total: 2 } } })
        }
        return Promise.resolve({ data: { data: items, meta: { page: 1, size: 50, total } } })
    })
}

/** The options of every item list request the mocked client got. */
export function itemCalls(get: Mock): { params: { path: { key: string }; query: Record<string, unknown> } }[] {
    return get.mock.calls.filter(([path]) => path === ITEMS).map(([, options]) => options)
}

/** The query of the latest item list request. */
export function lastItemQuery(get: Mock): Record<string, unknown> {
    return itemCalls(get).at(-1)?.params.query ?? {}
}

/** Mount the items page of a ruleset (stored as the chosen one) and let its requests settle. */
export async function mountItemsPage(route = '/items', rulesetKey: string | null = 'pvp') {
    if (rulesetKey !== null) localStorage.setItem('rauction.ruleset', rulesetKey)
    const result = await mountApp(ItemsView, { route: rulesetKey === null ? route : withRuleset(route, rulesetKey) })
    await flushPromises()
    return result
}
