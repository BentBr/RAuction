import { DEAL_FIELD_SPECS, DEAL_FIELDS, type DealField } from '@/utils/dealSettings'

import { ApiError } from './errors'

/** What the server said about a rejected request: a setting it names, or text for a parameter that is no setting. */
export type DealRejection = { field: DealField } | { text: string }

/**
 * The part of a 400 answer that belongs to the settings panel. An answer that names a setting
 * points at that field; one that names another parameter keeps the server's text; one that names
 * none is not about the settings at all (`null`).
 */
export function dealRejection(error: unknown): DealRejection | null {
    if (!(error instanceof ApiError) || error.status !== 400 || error.param === null) return null
    const field = DEAL_FIELDS.find((candidate) => DEAL_FIELD_SPECS[candidate].api === error.param)
    return field === undefined ? { text: error.message } : { field }
}
