import type { Mock } from 'vitest'

import type { Health, Ruleset, Scan } from '@/api/types'

import { DEAL_SETTINGS } from './fixtures'

interface Responses {
    rulesets?: Ruleset[]
    scans?: Scan[]
    scansTotal?: number
    health?: Health
}

/** Answer the rulesets, scans and health calls of the mocked client by path. */
export function respondByPath(get: Mock, responses: Responses): void {
    get.mockImplementation((path: string) => {
        if (path === '/api/v1/rulesets') {
            const list = responses.rulesets ?? []
            return Promise.resolve({ data: { data: list, meta: { page: 1, size: 100, total: list.length } } })
        }
        if (path === '/api/v1/health') return Promise.resolve({ data: { data: responses.health } })
        const scans = responses.scans ?? []
        return Promise.resolve({
            data: {
                data: scans,
                meta: { page: 1, size: 50, total: responses.scansTotal ?? scans.length },
                settings: DEAL_SETTINGS,
            },
        })
    })
}
