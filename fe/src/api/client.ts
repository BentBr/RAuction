import createClient, { type Middleware } from 'openapi-fetch'

import { ApiError } from './errors'
import type { ErrorBody } from './types'
import type { paths } from './schema'

function isErrorBody(value: unknown): value is { error: ErrorBody } {
    return typeof value === 'object' && value !== null && 'error' in value
}

/** Turn every non-success response into a typed `ApiError`, so a failed request always rejects. */
const errorTranslator: Middleware = {
    async onResponse({ response }) {
        if (response.ok) return response
        let body: unknown = null
        try {
            body = await response.clone().json()
        } catch {
            // A proxy error page or an empty body has no envelope.
        }
        const error: ErrorBody = isErrorBody(body)
            ? body.error
            : { code: response.status >= 500 ? 'unavailable' : 'internal', message: response.statusText }
        throw new ApiError(response.status, error)
    },
}

// The paths of the generated schema already carry the `/api/v1` prefix and the page is served
// from the same origin as the API (nginx or the dev server proxy `/api/`).
export const client = createClient<paths>({ baseUrl: '' })
client.use(errorTranslator)
