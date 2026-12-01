const KNOWN = ['poor', 'common', 'uncommon', 'rare', 'epic', 'legendary', 'artifact', 'heirloom'] as const

/**
 * The theme colour variable of an item quality as the catalogue spells it (`EPIC`, `RARE`, ...),
 * to be used as `rgb(var(--quality))` after assigning it to a custom property. An unknown or
 * missing quality reads as common.
 */
export function qualityVar(quality: string | null | undefined): string {
    const lower = quality?.toLowerCase()
    const name = KNOWN.find((known) => known === lower) ?? 'common'
    return `var(--v-theme-quality-${name})`
}
