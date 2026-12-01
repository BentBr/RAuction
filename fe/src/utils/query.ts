type QueryValue = string | null | (string | null)[] | undefined

interface IntOptions {
    min?: number
    max?: number
    /** Longest accepted digit string; keeps the value a safe integer. */
    maxDigits?: number
    allowed?: readonly number[]
}

/**
 * Parse a non-negative integer query parameter, or `null` for anything else (missing, junk, out of
 * range, not in `allowed`). `min` defaults to 1.
 */
export function parseOptionalInt(value: QueryValue, options: IntOptions = {}): number | null {
    const raw = Array.isArray(value) ? value[0] : value
    const { min = 1, max = Number.MAX_SAFE_INTEGER, maxDigits = 9, allowed } = options
    if (typeof raw !== 'string' || !new RegExp(`^\\d{1,${String(maxDigits)}}$`).test(raw)) return null
    const parsed = Number(raw)
    if (parsed < min || parsed > max) return null
    if (allowed !== undefined && !allowed.includes(parsed)) return null
    return parsed
}

/** Like `parseOptionalInt`, with a fallback instead of `null`, so a hand-edited URL never breaks a view. */
export function parseIntParam(value: QueryValue, fallback: number, options: IntOptions = {}): number {
    return parseOptionalInt(value, options) ?? fallback
}

/** The value of a query parameter that is `true` or `false` (anything else is `null`). */
export function parseBoolParam(value: QueryValue): boolean | null {
    const raw = Array.isArray(value) ? value[0] : value
    return raw === 'true' ? true : raw === 'false' ? false : null
}

/** The value a query parameter holds when it is one of `allowed`, else `null`. */
export function parseChoiceParam<T extends string>(value: QueryValue, allowed: readonly T[]): T | null {
    const raw = Array.isArray(value) ? value[0] : value
    return allowed.find((candidate) => candidate === raw) ?? null
}
