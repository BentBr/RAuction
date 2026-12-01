import { FACTIONS, type FactionKey } from './faction'

interface Figures {
    min_price: number | null
    quantity: number
    estimated_sold_per_day: number
}

/** The part of an item list row the comparison reads: the three factions' figures and the lowest price. */
export type FactionItem = Record<FactionKey, Figures> & { lowest_price: number | null }

/** The factions that list the item at the lowest price (several on a tie); none when nobody lists it. */
export function cheapestFactions(item: FactionItem, factions: readonly FactionKey[] = FACTIONS): FactionKey[] {
    if (item.lowest_price === null) return []
    return factions.filter((faction) => item[faction].min_price === item.lowest_price)
}

/** How many of the given factions (all three by default) list the item. */
export function listingFactionCount(
    item: Record<FactionKey, Figures>,
    factions: readonly FactionKey[] = FACTIONS,
): number {
    return factions.filter((faction) => item[faction].min_price !== null).length
}

/** The cheapest faction is worth emphasising only when at least two of the given factions list the item. */
export function isEmphasised(
    item: FactionItem,
    faction: FactionKey,
    factions: readonly FactionKey[] = FACTIONS,
): boolean {
    return listingFactionCount(item, factions) >= 2 && cheapestFactions(item, factions).includes(faction)
}

/** Units listed over the given factions (all three by default). */
export function totalQuantity(item: Record<FactionKey, Figures>, factions: readonly FactionKey[] = FACTIONS): number {
    return sum(item, factions, (figures) => figures.quantity)
}

/** Estimated units sold per day over the given factions (all three by default). */
export function totalSoldPerDay(item: Record<FactionKey, Figures>, factions: readonly FactionKey[] = FACTIONS): number {
    return sum(item, factions, (figures) => figures.estimated_sold_per_day)
}

function sum(
    item: Record<FactionKey, Figures>,
    factions: readonly FactionKey[],
    pick: (figures: Figures) => number,
): number {
    return factions.reduce((total, faction) => total + pick(item[faction]), 0)
}

/** The factions with the lowest of the given prices (several on a tie); a `null` price is not listed. */
export function cheapestOfPrices(prices: Record<FactionKey, number | null>): FactionKey[] {
    const listed = FACTIONS.flatMap((faction) => {
        const price = prices[faction]
        return price === null ? [] : [{ faction, price }]
    })
    const lowest = Math.min(...listed.map(({ price }) => price))
    return listed.filter(({ price }) => price === lowest).map(({ faction }) => faction)
}
