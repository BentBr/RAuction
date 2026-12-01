const counts = new Intl.NumberFormat('en-GB')

/** The largest item id the API takes (a 32-bit signed integer). */
export const MAX_ITEM_ID = 2_147_483_647

/** True for a whole number that can be an item id. */
export function isItemId(value: number): boolean {
    return Number.isInteger(value) && value >= 0 && value <= MAX_ITEM_ID
}

/** A count with thousands separators. */
export function formatCount(value: number): string {
    return counts.format(value)
}
