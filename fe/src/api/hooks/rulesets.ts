import { useQuery } from '@tanstack/vue-query'

import { client } from '../client'
import type { Ruleset } from '../types'
import { unwrap } from '../unwrap'

const MAX_PAGE_SIZE = 100

/** Every game ruleset with its auction houses (empty ones included; the caller decides what to show). */
export function useRulesets() {
    return useQuery({
        queryKey: ['rulesets'],
        queryFn: async (): Promise<Ruleset[]> => {
            const body = await unwrap(client.GET('/api/v1/rulesets', { params: { query: { size: MAX_PAGE_SIZE } } }))
            return body.data
        },
        staleTime: 60_000,
    })
}
