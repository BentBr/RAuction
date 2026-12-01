import { useQuery } from '@tanstack/vue-query'

import { client } from '../client'
import type { Health, HealthBody } from '../types'
import { unwrap } from '../unwrap'

const REFRESH_MS = 30_000

/** A health check with the timings the browser saw. */
export interface HealthReading {
    /** The response exactly as received, envelope included. */
    body: HealthBody
    health: Health
    /** Wall time of the request in milliseconds. */
    roundTripMs: number
    /** What the request cost outside the API handler: the round trip minus the server time, never negative. */
    networkMs: number
}

/** The part of a round trip that is not server time. */
export function networkMillis(roundTripMs: number, serverDurationUs: number): number {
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
