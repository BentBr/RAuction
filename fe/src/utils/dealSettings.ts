/**
 * The tunable settings of the suggested buys, in the order the summary lists them. Each is optional:
 * absent means the server default, or no limit for the ones the server has no default for
 * (`maxSold`, the prices and `maxCost`).
 */
export const DEAL_FIELDS = [
    'minDiscount',
    'minSold',
    'maxSold',
    'maxShare',
    'windowDays',
    'minDays',
    'priceMin',
    'priceMax',
    'maxCost',
] as const
export type DealField = (typeof DEAL_FIELDS)[number]

/** The fields that hold an amount of copper (a price per item, the most to spend on one deal). */
export const DEAL_AMOUNT_FIELDS = ['priceMin', 'priceMax', 'maxCost'] as const
export type DealAmountField = (typeof DEAL_AMOUNT_FIELDS)[number]

/** The fields that are whole numbers typed into one text field, in the order the panel shows them. */
export const DEAL_NUMBER_FIELDS = ['minDiscount', 'minSold', 'maxSold', 'maxShare', 'windowDays', 'minDays'] as const

/** The fields the server has a default for; the others have no limit until set. */
const DEFAULTED_FIELDS: readonly DealField[] = ['minDiscount', 'minSold', 'maxShare', 'windowDays', 'minDays']

/** What the user typed per field, in the unit the form shows (percent, units, days, copper). Empty means unset. */
export type DealSettings = Record<DealField, string>

/**
 * Why a field cannot be sent: out of `range`; `order` (both days fields typed, the minimum above the
 * look-back); one of the two typed against the other's server default (`overDefaultWindow` on the
 * minimum of days, `underDefaultMinDays` on the look-back); `belowMinSold` (the maximum sold per day
 * under the minimum in effect); or `priceOrder` (the highest price under the lowest).
 */
export type DealFieldError =
    'range' | 'order' | 'overDefaultWindow' | 'underDefaultMinDays' | 'belowMinSold' | 'priceOrder'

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

/** The most copper an amount may hold: 15 digits, as the item list's prices. */
export const MAX_AMOUNT = 999_999_999_999_999

export const DEAL_FIELD_SPECS: Record<DealField, FieldSpec> = {
    minDiscount: { key: 'min_discount', api: 'min_discount_bps', min: 0, max: 100, percent: true },
    minSold: { key: 'min_sold', api: 'min_sold_per_day', min: 0, max: 1_000_000, percent: false },
    maxSold: { key: 'max_sold', api: 'max_sold_per_day', min: 0, max: 1_000_000, percent: false },
    maxShare: { key: 'max_share', api: 'max_share_bps', min: 0, max: 100, percent: true },
    windowDays: { key: 'window_days', api: 'window_days', min: 1, max: 30, percent: false },
    minDays: { key: 'min_days', api: 'min_days', min: 1, max: 30, percent: false },
    priceMin: { key: 'price_min', api: 'price_min', min: 0, max: MAX_AMOUNT, percent: false },
    priceMax: { key: 'price_max', api: 'price_max', min: 0, max: MAX_AMOUNT, percent: false },
    maxCost: { key: 'max_cost', api: 'max_cost', min: 1, max: MAX_AMOUNT, percent: false },
}

/** Every query key the settings own. */
export const DEAL_QUERY_KEYS: readonly string[] = DEAL_FIELDS.map((field) => DEAL_FIELD_SPECS[field].key)

/** The longest text a field takes; keeps a value a safe integer. */
export const MAX_FIELD_LENGTH = 7

export const EMPTY_DEAL_SETTINGS: DealSettings = {
    minDiscount: '',
    minSold: '',
    maxSold: '',
    maxShare: '',
    windowDays: '',
    minDays: '',
    priceMin: '',
    priceMax: '',
    maxCost: '',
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
    return Object.fromEntries(DEAL_FIELDS.map((field) => [field, read(DEAL_FIELD_SPECS[field].key)])) as DealSettings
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
export function fieldValue(settings: DealSettings, field: DealField): number | null {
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
        if (settings[field] !== '' && fieldValue(settings, field) === null) errors[field] = 'range'
    }
    const maxSold = fieldValue(settings, 'maxSold')
    const minSold = settings.minSold === '' ? (defaults?.min_sold_per_day ?? null) : fieldValue(settings, 'minSold')
    if (maxSold !== null && minSold !== null && maxSold < minSold) errors.maxSold = 'belowMinSold'
    const priceMin = fieldValue(settings, 'priceMin')
    const priceMax = fieldValue(settings, 'priceMax')
    if (priceMin !== null && priceMax !== null && priceMax < priceMin) errors.priceMax = 'priceOrder'
    const window = fieldValue(settings, 'windowDays')
    const days = fieldValue(settings, 'minDays')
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
        case 'maxSold':
        case 'priceMin':
        case 'priceMax':
        case 'maxCost':
            return ''
    }
}

/** The API values of the set settings, keyed by API parameter (percent as basis points). */
export function dealSettingsToApi(settings: DealSettings): Record<string, number> {
    const api: Record<string, number> = {}
    for (const field of DEAL_FIELDS) {
        const value = fieldValue(settings, field)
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
        const typed = fieldValue(settings, field)
        if (typed !== null) return [{ field, value: String(typed), set: true }]
        return defaults === null || !DEFAULTED_FIELDS.includes(field)
            ? []
            : [{ field, value: defaultText(field, defaults), set: false }]
    })
}

/**
 * Judging a value needs a server default the page does not know yet: exactly one of the two days
 * fields holds a value, or a maximum sold per day is typed without a minimum.
 */
export function needsDealDefaults(settings: DealSettings): boolean {
    return (
        (settings.windowDays === '') !== (settings.minDays === '') ||
        (settings.maxSold !== '' && settings.minSold === '')
    )
}
