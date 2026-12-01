import type { ErrorCode } from '@/api/types'

export default {
    errors: {
        ...({
            invalid_parameter: 'The request was rejected: a parameter is out of range.',
            not_found: 'Not found.',
            unavailable: 'The service is unavailable. Try again in a moment.',
            internal: 'The service failed to answer the request.',
        } satisfies Record<ErrorCode, string>),
        unknown: 'The request could not be completed. Check the connection.',
        stale: 'Could not refresh. Showing the last loaded data.',
        retry: 'Retry',
    },
}
