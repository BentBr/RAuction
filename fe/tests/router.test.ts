import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it } from 'vitest'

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
