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

/** How many factions list the item. */
export function listingFactionCount(item: Record<FactionKey, Figures>): number {
    return FACTIONS.filter((faction) => item[faction].min_price !== null).length
}

/** The cheapest faction is worth emphasising only when at least two factions list the item. */
export function isEmphasised(item: FactionItem, faction: FactionKey): boolean {
    return listingFactionCount(item) >= 2 && cheapestFactions(item).includes(faction)
}

/** Units listed over the three factions. */
export function totalQuantity(item: Record<FactionKey, Figures>): number {
    return sum(item, (figures) => figures.quantity)
}

/** Estimated units sold per day over the three factions. */
export function totalSoldPerDay(item: Record<FactionKey, Figures>): number {
    return sum(item, (figures) => figures.estimated_sold_per_day)
}

function sum(item: Record<FactionKey, Figures>, pick: (figures: Figures) => number): number {
    return FACTIONS.reduce((total, faction) => total + pick(item[faction]), 0)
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
