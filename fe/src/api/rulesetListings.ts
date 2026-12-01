import type { Ruleset } from './types'

/** A ruleset is offered when at least one of its houses has listings. */
export function hasListings(ruleset: Ruleset): boolean {
    return ruleset.markets.some((market) => !market.empty)
}

/** Listings (items and commodities) over all houses of the ruleset. */
export function totalListings(ruleset: Ruleset): number {
    return ruleset.markets.reduce(
        (sum, market) => sum + market.items.listing_count + market.commodities.listing_count,
        0,
    )
}
