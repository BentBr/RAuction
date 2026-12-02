interface VariantFigures {
    variant: string
    min_price: number | null
}

/** What a variant's text is made of: the API's variant label has these two fields (the stats are snake_case words). */
export interface VariantLabelParts {
    readonly name: string | null
    readonly stats: readonly string[]
}

/** A variant's label as the API sends it; `null` when the key is unknown. */
export type MaybeVariantLabel = VariantLabelParts | null

/** What `variantText` needs of the translator: a message by key and whether a key exists. */
export interface VariantTranslator {
    t: (key: string, named?: Record<string, unknown>) => string
    has: (key: string) => boolean
}

function statText(stat: string, { t, has }: VariantTranslator): string {
    const key = `variant.stats.${stat}`
    if (has(key)) return t(key)
    const words = stat.replaceAll('_', ' ')
    return words.charAt(0).toUpperCase() + words.slice(1)
}

/** The stat kinds of a variant label as one text: "Agility, Stamina". */
export function statsText(stats: readonly string[], translator: VariantTranslator): string {
    return stats.map((stat) => statText(stat, translator)).join(translator.t('variant.listSeparator'))
}

/**
 * How a variant reads: "Standard" for the plain item, "of the Monkey (Agility, Stamina)" for a named
 * one, "of the Monkey" when its stats are unknown and "Agility, Stamina" when only the stats are
 * known. The raw key shows when nothing is known.
 */
export function variantText(key: string, label: MaybeVariantLabel, translator: VariantTranslator): string {
    const { t } = translator
    if (key === '') return t('variant.standard')
    if (label === null) return key
    const { name, stats } = label
    const joined = statsText(stats, translator)
    const head = name === null ? joined : stats.length === 0 ? name : t('variant.named', { name, stats: joined })
    return head === '' ? key : head
}

/** Whether an option's text matches a search: every word of the query appears in it, ignoring case. */
export function matchesVariant(title: string, query: string): boolean {
    const text = title.toLowerCase()
    return query
        .toLowerCase()
        .split(/\s+/)
        .every((word) => text.includes(word))
}

/** The label of each variant over the factions (the first one known wins), keyed by variant. */
export function variantLabels<L extends VariantLabelParts>(
    lists: readonly (readonly { variant: string; variant_label: L | null }[])[],
): Map<string, L | null> {
    const labels = new Map<string, L | null>()
    for (const { variant, variant_label } of lists.flat()) {
        if (labels.get(variant) == null) labels.set(variant, variant_label)
    }
    return labels
}

function rank(key: string, label: MaybeVariantLabel): number {
    if (key === '') return 0
    return label?.name != null ? 1 : 2
}

/** The variants as a list reads best: the plain item, named ones by name, then the rest by key. */
export function sortVariantOptions(keys: readonly string[], labels: ReadonlyMap<string, MaybeVariantLabel>): string[] {
    return [...keys].sort((a, b) => {
        const labelA = labels.get(a) ?? null
        const labelB = labels.get(b) ?? null
        return (
            rank(a, labelA) - rank(b, labelB) ||
            (labelA?.name ?? '').localeCompare(labelB?.name ?? '') ||
            a.localeCompare(b)
        )
    })
}

/**
 * The variants of an item over its factions, cheapest first (the one nobody lists last, the plain
 * item before others on a tie), each once.
 */
export function mergeVariants(lists: readonly (readonly VariantFigures[])[]): string[] {
    const cheapest = new Map<string, number | null>()
    for (const { variant, min_price } of lists.flat()) {
        const known = cheapest.get(variant)
        const better = known === undefined || (min_price !== null && (known === null || min_price < known))
        if (better) cheapest.set(variant, min_price)
    }
    return [...cheapest.entries()]
        .sort(([variantA, a], [variantB, b]) => {
            if (a === null || b === null) return a === b ? variantA.localeCompare(variantB) : a === null ? 1 : -1
            return a - b || variantA.localeCompare(variantB)
        })
        .map(([variant]) => variant)
}

/** The variant an item opens on: the plain item when any faction lists it, otherwise the cheapest listed variant. */
export function defaultVariant(lists: readonly (readonly VariantFigures[])[]): string {
    const plainListed = lists.some((list) =>
        list.some(({ variant, min_price }) => variant === '' && min_price !== null),
    )
    return plainListed ? '' : (mergeVariants(lists)[0] ?? '')
}

/** The variant a view shows: the one asked for when the item has it, otherwise `fallback`. */
export function resolveVariant(requested: string | null, variants: readonly string[], fallback: string): string {
    return requested !== null && variants.includes(requested) ? requested : fallback
}

/** The lowest price of one variant in each faction (`null` where it is not listed), keyed by faction. */
export function variantPrices<K extends string>(
    factions: Record<K, { variants: readonly VariantFigures[] }>,
    variant: string,
): Record<K, number | null> {
    const prices = {} as Record<K, number | null>
    for (const faction of Object.keys(factions) as K[]) {
        prices[faction] = factions[faction].variants.find((entry) => entry.variant === variant)?.min_price ?? null
    }
    return prices
}
