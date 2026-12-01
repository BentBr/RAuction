const KNOWN = ['poor', 'common', 'uncommon', 'rare', 'epic', 'legendary', 'artifact', 'heirloom'] as const

/**
 * The theme colour variable of an item quality as the catalogue spells it (`EPIC`, `RARE`, ...),
 * to be used as `rgb(var(--quality))` after assigning it to a custom property. An unknown or
 * missing quality reads as common.
 */
export function qualityVar(quality: string | null | undefined): string {
    return `var(--v-theme-quality-${qualityName(quality)})`
}

/** The same for the item tooltip, whose colours are made for its dark surface. */
export function tooltipQualityVar(quality: string | null | undefined): string {
    return `var(--v-theme-tooltip-quality-${qualityName(quality)})`
}

function qualityName(quality: string | null | undefined): string {
    const lower = quality?.toLowerCase()
    return KNOWN.find((known) => known === lower) ?? 'common'
}
