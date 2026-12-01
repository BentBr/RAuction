const counts = new Intl.NumberFormat('en-GB')

/** A count with thousands separators. */
export function formatCount(value: number): string {
    return counts.format(value)
}
