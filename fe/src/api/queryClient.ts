import { QueryClient } from '@tanstack/vue-query'

import { isRetryable } from './errors'

const MAX_RETRIES = 2

/** `retry: false` switches retrying off (tests); by default only unavailable or failing services are retried. */
export function createQueryClient(options: { retry?: false } = {}): QueryClient {
    return new QueryClient({
        defaultOptions: {
            queries: {
                staleTime: 30_000,
                refetchOnWindowFocus: false,
                retry: options.retry ?? ((count, error) => count < MAX_RETRIES && isRetryable(error)),
            },
        },
    })
}

export const queryClient = createQueryClient()
