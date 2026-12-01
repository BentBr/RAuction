import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it } from 'vitest'

import { previousPage, trackPreviousPage } from '@/router/previousPage'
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

describe('previous page', () => {
    async function tracked() {
        const router = createRouter({ history: createMemoryHistory(), routes })
        trackPreviousPage(router)
        await router.push('/items?quality=RARE')
        return router
    }

    it('is unknown before the app has navigated from a page', async () => {
        const router = await tracked()
        expect(previousPage(router)).toBeNull()
    })

    it('is the address left when moving to another path', async () => {
        const router = await tracked()
        await router.push('/items/7')
        expect(previousPage(router)).toBe('/items?quality=RARE')
    })

    it('ignores changes of the query on one page and keeps the filters of the last one', async () => {
        const router = await tracked()
        await router.replace('/items?quality=EPIC')
        await router.push('/items/7')
        await router.replace('/items/7?variant=b%3A5')
        expect(previousPage(router)).toBe('/items?quality=EPIC')
    })
})
