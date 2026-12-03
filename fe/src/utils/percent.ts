/** Tenths of a percent as text with one decimal: `125` reads `12.5`. */
export function formatTenths(tenths: number): string {
    return `${String(Math.floor(tenths / 10))}.${String(tenths % 10)}`
}

/** Basis points as a percent: whole when it is, else with one decimal (rounded half up, integers only). */
export function bpsAsPercent(bps: number): string {
    const tenths = Math.floor((bps + 5) / 10)
    return tenths % 10 === 0 ? String(tenths / 10) : formatTenths(tenths)
}
