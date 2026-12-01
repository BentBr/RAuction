import type { Mock } from 'vitest'

import type { Ruleset, Scan } from '@/api/types'

interface Responses {
    rulesets?: Ruleset[]
    scans?: Scan[]
    scansTotal?: number
}

/** Answer the rulesets and scans calls of the mocked client by path. */
export function respondByPath(get: Mock, responses: Responses): void {
    get.mockImplementation((path: string) => {
        if (path === '/api/v1/rulesets') {
            const list = responses.rulesets ?? []
            return Promise.resolve({ data: { data: list, meta: { page: 1, size: 100, total: list.length } } })
        }
        const scans = responses.scans ?? []
        return Promise.resolve({
            data: { data: scans, meta: { page: 1, size: 50, total: responses.scansTotal ?? scans.length } },
        })
    })
}
