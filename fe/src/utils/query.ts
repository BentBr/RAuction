type QueryValue = string | null | (string | null)[] | undefined

/**
 * Parse a positive integer query parameter. Anything else (missing, junk, out of range, not in
 * `allowed`) gives the fallback, so a hand-edited URL never breaks a view.
 */
export function parseIntParam(
    value: QueryValue,
    fallback: number,
    options: { min?: number; max?: number; allowed?: readonly number[] } = {},
): number {
    const raw = Array.isArray(value) ? value[0] : value
    if (typeof raw !== 'string' || !/^\d{1,9}$/.test(raw)) return fallback
    const parsed = Number(raw)
    const { min = 1, max = Number.MAX_SAFE_INTEGER, allowed } = options
    if (parsed < min || parsed > max) return fallback
    if (allowed !== undefined && !allowed.includes(parsed)) return fallback
    return parsed
}
