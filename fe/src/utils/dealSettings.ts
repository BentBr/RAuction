/** The tunable thresholds of the suggested buys. Each is optional: absent means the server default. */
export const DEAL_FIELDS = ['minDiscount', 'minSold', 'maxShare', 'windowDays', 'minDays'] as const
export type DealField = (typeof DEAL_FIELDS)[number]

/** What the user typed per field, in the unit the form shows (percent, units, days). Empty means unset. */
export type DealSettings = Record<DealField, string>

/**
 * Why a field cannot be sent: out of `range`; `order` (both days fields typed, the minimum above the
 * look-back); or one of the two typed against the other's server default (`overDefaultWindow` on
 * the minimum of days, `underDefaultMinDays` on the look-back).
 */
export type DealFieldError = 'range' | 'order' | 'overDefaultWindow' | 'underDefaultMinDays'

/** The server defaults the form compares against and shows; the same five values the API reports. */
export interface DealDefaults {
    min_discount_bps: number
    min_sold_per_day: number
    max_share_bps: number
    window_days: number
    min_days: number
}

interface FieldSpec {
    /** URL query key. */
    key: string
    /** API query key. */
    api: string
    min: number
    max: number
    /** The form shows a percent; the API takes basis points. */
    percent: boolean
}

export const DEAL_FIELD_SPECS: Record<DealField, FieldSpec> = {
    minDiscount: { key: 'min_discount', api: 'min_discount_bps', min: 0, max: 100, percent: true },
    minSold: { key: 'min_sold', api: 'min_sold_per_day', min: 0, max: 1_000_000, percent: false },
    maxShare: { key: 'max_share', api: 'max_share_bps', min: 0, max: 100, percent: true },
    windowDays: { key: 'window_days', api: 'window_days', min: 1, max: 30, percent: false },
    minDays: { key: 'min_days', api: 'min_days', min: 1, max: 30, percent: false },
}

/** Every query key the settings own. */
export const DEAL_QUERY_KEYS: readonly string[] = DEAL_FIELDS.map((field) => DEAL_FIELD_SPECS[field].key)

/** The longest text a field takes; keeps a value a safe integer. */
export const MAX_FIELD_LENGTH = 7

export const EMPTY_DEAL_SETTINGS: DealSettings = {
    minDiscount: '',
    minSold: '',
    maxShare: '',
    windowDays: '',
    minDays: '',
}

type QueryValue = string | null | (string | null)[] | undefined

/**
 * The settings a URL carries. A value is kept as typed, however long, so a bad one is shown and
 * reported as out of range instead of being cut into a different valid number.
 */
export function parseDealSettings(query: Record<string, QueryValue>): DealSettings {
    const read = (key: string): string => {
        const raw = query[key]
        const value = Array.isArray(raw) ? raw[0] : raw
        return typeof value === 'string' ? value.trim() : ''
    }
    return {
        minDiscount: read(DEAL_FIELD_SPECS.minDiscount.key),
        minSold: read(DEAL_FIELD_SPECS.minSold.key),
        maxShare: read(DEAL_FIELD_SPECS.maxShare.key),
        windowDays: read(DEAL_FIELD_SPECS.windowDays.key),
        minDays: read(DEAL_FIELD_SPECS.minDays.key),
    }
}

/** True when any setting is set, i.e. differs from the server default. */
export function hasDealSettings(settings: DealSettings): boolean {
    return DEAL_FIELDS.some((field) => settings[field] !== '')
}

/** Whole percent to basis points (`12` is `1200`); `null` for a number that is not a whole percent. */
export function percentToBps(percent: number): number | null {
    return Number.isInteger(percent) ? percent * 100 : null
}

/** The number a field holds, or `null` when it is unset or not a whole number in its range. */
function valueOf(settings: DealSettings, field: DealField): number | null {
    const spec = DEAL_FIELD_SPECS[field]
    const text = settings[field]
    if (!/^\d+$/.test(text)) return null
    const value = Number(text)
    return value >= spec.min && value <= spec.max ? value : null
}

/**
 * Which fields cannot be sent, and why. A minimum of days above the look-back is an error; when
 * only one of the two is typed it is compared with the other's server default (once known).
 */
export function validateDealSettings(
    settings: DealSettings,
    defaults: DealDefaults | null = null,
): Partial<Record<DealField, DealFieldError>> {
    const errors: Partial<Record<DealField, DealFieldError>> = {}
    for (const field of DEAL_FIELDS) {
        if (settings[field] !== '' && valueOf(settings, field) === null) errors[field] = 'range'
    }
    const window = valueOf(settings, 'windowDays')
    const days = valueOf(settings, 'minDays')
    if (window !== null && days !== null) {
        if (days > window) errors.minDays = 'order'
    } else if (defaults !== null) {
        if (days !== null && settings.windowDays === '' && days > defaults.window_days) {
            errors.minDays = 'overDefaultWindow'
        }
        if (window !== null && settings.minDays === '' && window < defaults.min_days) {
            errors.windowDays = 'underDefaultMinDays'
        }
    }
    return errors
}

/** Basis points as a percent: whole when it is, else with one decimal (rounded half up, integers only). */
function bpsAsPercent(bps: number): string {
    const tenths = Math.floor((bps + 5) / 10)
    return tenths % 10 === 0 ? String(tenths / 10) : formatTenths(tenths)
}

/** The server default of a field as the form shows it (percent for the percent fields). */
export function defaultText(field: DealField, defaults: DealDefaults): string {
    switch (field) {
        case 'minDiscount':
            return bpsAsPercent(defaults.min_discount_bps)
        case 'maxShare':
            return bpsAsPercent(defaults.max_share_bps)
        case 'minSold':
            return String(defaults.min_sold_per_day)
        case 'windowDays':
            return String(defaults.window_days)
        case 'minDays':
            return String(defaults.min_days)
    }
}

/** The API values of the set settings, keyed by API parameter (percent as basis points). */
export function dealSettingsToApi(settings: DealSettings): Record<string, number> {
    const api: Record<string, number> = {}
    for (const field of DEAL_FIELDS) {
        const value = valueOf(settings, field)
        const sent = value !== null && DEAL_FIELD_SPECS[field].percent ? percentToBps(value) : value
        if (sent !== null) api[DEAL_FIELD_SPECS[field].api] = sent
    }
    return api
}

/**
 * The discount of buying at `price` against `reference`, in tenths of a percent (integer, rounded
 * half up), or `null` without a usable reference. A price above the reference counts as no discount.
 */
export function discountTenths(price: number, reference: number): number | null {
    if (!Number.isFinite(reference) || reference <= 0) return null
    const saved = Math.max(0, reference - price)
    return Math.floor((saved * 2000 + reference) / (2 * reference))
}

/** Tenths of a percent as text with one decimal: `125` reads `12.5`. */
export function formatTenths(tenths: number): string {
    return `${String(Math.floor(tenths / 10))}.${String(tenths % 10)}`
}

/** One setting as it applies: its value as the form shows it, and whether the user set it. */
export interface EffectiveSetting {
    field: DealField
    value: string
    set: boolean
}

/**
 * The values in effect: a valid typed value, else the server default (left out while the defaults
 * are not known).
 */
export function effectiveDealSettings(settings: DealSettings, defaults: DealDefaults | null): EffectiveSetting[] {
    return DEAL_FIELDS.flatMap((field): EffectiveSetting[] => {
        const typed = valueOf(settings, field)
        if (typed !== null) return [{ field, value: String(typed), set: true }]
        return defaults === null ? [] : [{ field, value: defaultText(field, defaults), set: false }]
    })
}

/** Exactly one of the two days fields holds a value: judging it needs the other one's default. */
export function needsDealDefaults(settings: DealSettings): boolean {
    return (settings.windowDays === '') !== (settings.minDays === '')
}
