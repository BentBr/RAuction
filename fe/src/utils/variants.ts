interface VariantFigures {
    variant: string
    min_price: number | null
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

/** The variant a view shows: the one asked for when the item has it, otherwise the plain item, otherwise the cheapest. */
export function resolveVariant(requested: string | null, variants: readonly string[]): string {
    if (requested !== null && variants.includes(requested)) return requested
    return variants.includes('') ? '' : (variants[0] ?? '')
}
