import type { ErrorBody, ErrorCode } from './types'

const KNOWN_CODES: readonly ErrorCode[] = ['invalid_parameter', 'not_found', 'unavailable', 'internal']

/** An error response of the API (`{ error: { code, message, param? } }`) with its HTTP status. */
export class ApiError extends Error {
    readonly status: number
    readonly code: ErrorCode
    readonly param: string | null

    constructor(status: number, body: ErrorBody) {
        super(body.message)
        this.name = 'ApiError'
        this.status = status
        this.code = body.code
        this.param = body.param ?? null
    }
}

/** Retrying cannot fix a rejected request, only an unavailable or failing service. */
export function isRetryable(error: unknown): boolean {
    return !(error instanceof ApiError) || error.status >= 500
}

/** The i18n key of the user-facing text of any error a request can end in. */
export function errorMessageKey(error: unknown): string {
    if (error instanceof ApiError && KNOWN_CODES.includes(error.code)) return `errors.${error.code}`
    return 'errors.unknown'
}
