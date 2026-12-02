import { type QueryClient, useQuery, useQueryClient } from '@tanstack/vue-query'

import { client } from '../client'
import type { Ruleset } from '../types'
import { unwrap } from '../unwrap'

const MAX_PAGE_SIZE = 100
/** How often an overdue update is asked for again, and the shortest wait between two checks. */
const RECHECK_MS = 60_000
/** A publication takes about this long to be downloaded and stored after it is due. */
const STORE_DELAY_MS = 60_000
/** How often to look while no house has published anything yet. */
const IDLE_CHECK_MS = 5 * 60_000
/** Queries whose answers do not depend on the scans. */
const SCAN_INDEPENDENT = new Set<unknown>(['rulesets', 'health', 'categories', 'item-tooltip', 'dealDefaults'])

/**
 * How long to wait before asking for the rulesets again: until shortly after the earliest expected
 * update of any ruleset, and once that is overdue every minute until the scan shows up. Every five
 * minutes while nothing was published yet.
 */
export function rulesetsRecheckMs(rulesets: readonly Ruleset[], nowMs: number): number {
    const due = rulesets
        .map((ruleset) => (ruleset.next_expected_at === null ? Number.NaN : Date.parse(ruleset.next_expected_at)))
        .filter((time) => !Number.isNaN(time))
    if (due.length === 0) return IDLE_CHECK_MS
    return Math.max(RECHECK_MS, Math.min(...due) + STORE_DELAY_MS - nowMs)
}

/** The newest scan of each ruleset, to tell whether one arrived. */
const scanStamp = (rulesets: readonly Ruleset[]): string =>
    rulesets.map((ruleset) => `${ruleset.key}=${ruleset.last_scan_at ?? ''}`).join('|')

/** Ask again for everything on screen that a new scan changes (lists, deals, histories, scans). */
async function refreshScanData(queryClient: QueryClient): Promise<void> {
    await queryClient.invalidateQueries({ predicate: (query) => !SCAN_INDEPENDENT.has(query.queryKey[0]) })
}

/**
 * Every game ruleset with its auction houses (empty ones included; the caller decides what to show).
 * Asked for again when the next update is due (see {@link rulesetsRecheckMs}) and when the viewer
 * returns to the page, so an open page learns about new scans; when one arrived, the data that
 * depends on the scans is refreshed too.
 */
export function useRulesets() {
    const queryClient = useQueryClient()
    return useQuery({
        queryKey: ['rulesets'],
        queryFn: async (): Promise<Ruleset[]> => {
            const body = await unwrap(client.GET('/api/v1/rulesets', { params: { query: { size: MAX_PAGE_SIZE } } }))
            const previous = queryClient.getQueryData<Ruleset[]>(['rulesets'])
            if (previous !== undefined && scanStamp(previous) !== scanStamp(body.data)) {
                void refreshScanData(queryClient)
            }
            return body.data
        },
        staleTime: 60_000,
        refetchInterval: (query) =>
            query.state.data === undefined ? false : rulesetsRecheckMs(query.state.data, Date.now()),
        refetchOnWindowFocus: true,
    })
}
