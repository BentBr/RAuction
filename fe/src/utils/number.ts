import { dateLocale } from './locale'

const counts = new Map<string, Intl.NumberFormat>()

/** A count formatter in the browser's locale, the same helper that picks the locale of dates and times. */
function countFormat(): Intl.NumberFormat {
    const locale = dateLocale()
    const key = locale ?? ''
    const known = counts.get(key)
    if (known !== undefined) return known
    const created = new Intl.NumberFormat(locale)
    counts.set(key, created)
    return created
}

/** The largest item id the API takes (a 32-bit signed integer). */
export const MAX_ITEM_ID = 2_147_483_647

/** True for a whole number that can be an item id. */
export function isItemId(value: number): boolean {
    return Number.isInteger(value) && value >= 0 && value <= MAX_ITEM_ID
}

/** A count with thousands separators. */
export function formatCount(value: number): string {
    return countFormat().format(value)
}
