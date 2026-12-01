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

/** The entry of one variant in a faction's variants, `undefined` where the faction does not list it. */
export function listedVariant<V extends { variant: string; min_price: number | null }>(
    variants: readonly V[],
    variant: string,
): V | undefined {
    const found = variants.find((entry) => entry.variant === variant)
    return found?.min_price === null ? undefined : found
}
