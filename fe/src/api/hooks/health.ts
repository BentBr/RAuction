import { useQuery } from '@tanstack/vue-query'

import { client } from '../client'
import type { Health, HealthBody } from '../types'
import { unwrap } from '../unwrap'

const REFRESH_MS = 30_000

/** A health check with the timings the browser saw. */
export interface HealthReading {
    /** The parsed response body, envelope included (the data as the API sent it, not the literal bytes). */
    body: HealthBody
    health: Health
    /** Wall time of the request in milliseconds. */
    roundTripMs: number
    /** What the request cost outside the API handler: the round trip minus the server time, never negative; `null` when a timing is not a finite number. */
    networkMs: number | null
}

/** The part of a round trip that is not server time; `null` when either timing is not a finite number. */
export function networkMillis(roundTripMs: number, serverDurationUs: number): number | null {
    if (!Number.isFinite(roundTripMs) || !Number.isFinite(serverDurationUs)) return null
    return Math.max(0, roundTripMs - serverDurationUs / 1000)
}

/** The service health, checked again every 30 seconds. A failed check is shown, never retried silently. */
export function useHealth() {
    return useQuery({
        queryKey: ['health'],
        queryFn: async (): Promise<HealthReading> => {
            const started = performance.now()
            const body = await unwrap(client.GET('/api/v1/health'))
            const roundTripMs = performance.now() - started
            return {
                body,
                health: body.data,
                roundTripMs,
                networkMs: networkMillis(roundTripMs, body.data.server_duration_us),
            }
        },
        refetchInterval: REFRESH_MS,
        staleTime: 0,
        retry: false,
    })
}
