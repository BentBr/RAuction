import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it } from 'vitest'

import { rememberListSearch } from '@/router/listSearch'
import { addRulesetGuard } from '@/router/rulesetGuard'
import { routes } from '@/router'

async function resolve(path: string): Promise<string> {
    const router = createRouter({ history: createMemoryHistory(), routes })
    await router.push(path)
    return router.currentRoute.value.fullPath
}

describe('routes', () => {
    it.each([
        ['/', '/deals'],
        ['/deals', '/deals'],
        ['/items', '/items'],
        ['/items/42', '/items/42'],
        ['/scans', '/scans'],
        ['/scans?page=2', '/scans?page=2'],
        ['/health', '/health'],
        ['/nowhere', '/deals'],
        ['/items/abc', '/deals'],
    ])('%s ends at %s', async (path, expected) => {
        expect(await resolve(path)).toBe(expected)
    })
})

describe('remembered list search', () => {
    function app() {
        setActivePinia(createPinia())
        const router = createRouter({ history: createMemoryHistory(), routes })
        addRulesetGuard(router)
        rememberListSearch(router)
        return router
    }
    const stored = (): unknown => JSON.parse(localStorage.getItem('rauction.listSearch') ?? 'null')

    it('reopens a list with the search it was left with when it is entered from another page', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&search=grog&page=2')
        await router.push('/items/7?ruleset=pvp')
        await router.push('/items')
        expect(router.currentRoute.value.fullPath).toBe('/items?search=grog&page=2&ruleset=pvp')
    })

    it('keeps the searches of the two lists apart', async () => {
        const router = app()
        await router.push('/deals?ruleset=pvp&min_sold=50&faction=horde')
        await router.push('/items?ruleset=pvp&search=grog')
        await router.push('/deals')
        expect(router.currentRoute.value.fullPath).toBe('/deals?min_sold=50&faction=horde&ruleset=pvp')
        await router.push('/items')
        expect(router.currentRoute.value.fullPath).toBe('/items?search=grog&ruleset=pvp')
    })

    it('remembers the search as the page last changed it', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&search=grog')
        await router.replace('/items?ruleset=pvp&search=ale&quality=RARE')
        await router.push('/scans')
        await router.push('/items')
        expect(router.currentRoute.value.query).toEqual({ search: 'ale', quality: 'RARE', ruleset: 'pvp' })
    })

    it('takes an address that carries a search as it is', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&search=grog')
        await router.push('/scans')
        await router.push('/items?quality=EPIC')
        expect(router.currentRoute.value.query).toEqual({ quality: 'EPIC', ruleset: 'pvp' })
    })

    it('clears the search when the plain address is opened on the list itself', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&search=grog')
        await router.push('/items?ruleset=pvp')
        expect(router.currentRoute.value.fullPath).toBe('/items?ruleset=pvp')
        await router.push('/scans')
        await router.push('/items')
        expect(router.currentRoute.value.fullPath).toBe('/items?ruleset=pvp')
    })

    it('brings the search of an earlier visit back on the first page of a visit', async () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        localStorage.setItem(
            'rauction.listSearch',
            JSON.stringify({
                last: 'deals',
                searches: { deals: { ruleset: 'pvp', query: { min_sold: '50', faction: 'horde', page: '2' } } },
            }),
        )
        const router = app()
        await router.push('/')
        expect(router.currentRoute.value.fullPath).toBe('/deals?min_sold=50&faction=horde&page=2')
    })

    it('drops the page and the factions of a search made in another ruleset', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&search=grog&factions=horde&page=4')
        await router.push('/scans?ruleset=normal')
        await router.push('/items')
        expect(router.currentRoute.value.query).toEqual({ search: 'grog', ruleset: 'normal' })
    })

    it('keeps a repeated key and stores the search for the next visit', async () => {
        const router = app()
        await router.push('/items?ruleset=pvp&factions=horde&factions=alliance')
        expect(stored()).toEqual({
            last: 'items',
            searches: { items: { ruleset: 'pvp', query: { factions: ['horde', 'alliance'] } } },
        })
    })

    it('does not record pages that are no list', async () => {
        const router = app()
        await router.push('/scans?ruleset=pvp&page=2')
        expect(stored()).toBeNull()
    })

    it.each([
        ['text that is no JSON', 'not json'],
        ['a list', '[1]'],
        ['a search without a query', '{"last":"nowhere","searches":{"items":{"ruleset":"pvp"}}}'],
        ['values that are no text', '{"searches":{"items":{"query":{"page":2,"search":null,"factions":[1]}}}}'],
    ])('ignores stored data that is %s', async (_name, text) => {
        localStorage.setItem('rauction.listSearch', text)
        const router = app()
        await router.push('/items')
        expect(router.currentRoute.value.fullPath).toBe('/items')
    })
})
