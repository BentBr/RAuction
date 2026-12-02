/**
 * Every item quality the catalogue can name, spelled as it sends them, lowest first. This is the one
 * list: the filter, the labels (`items.quality`), the colour helpers below and the theme tokens
 * (`QualityTokens`) all follow it.
 */
export const QUALITIES = ['POOR', 'COMMON', 'UNCOMMON', 'RARE', 'EPIC', 'LEGENDARY', 'ARTIFACT', 'HEIRLOOM'] as const
export type Quality = (typeof QUALITIES)[number]

/**
 * The qualities the item list filter offers: the ones items of this game version have. `ARTIFACT`
 * and `HEIRLOOM` are known (an item that carries one gets its label and colour) but not offered.
 */
export const FILTER_QUALITIES = [
    'POOR',
    'COMMON',
    'UNCOMMON',
    'RARE',
    'EPIC',
    'LEGENDARY',
] as const satisfies readonly Quality[]
export type FilterQuality = (typeof FILTER_QUALITIES)[number]

type QualityName = Lowercase<Quality>

/** The theme colours every quality needs: one for the page and one for the item tooltip. */
export type QualityTokens = Record<`quality-${QualityName}` | `tooltip-quality-${QualityName}`, string>

const NAMES: readonly string[] = QUALITIES.map((quality) => quality.toLowerCase())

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
    return NAMES.find((known) => known === lower) ?? 'common'
}
