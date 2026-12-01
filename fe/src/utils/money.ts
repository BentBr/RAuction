const COPPER_PER_SILVER = 100
const COPPER_PER_GOLD = 10_000

export interface Money {
    gold: number
    silver: number
    copper: number
}

/** Split an amount of copper into gold, silver and copper. The sign is not part of the result. */
export function formatMoney(copper: number): Money {
    const amount = Math.abs(Math.trunc(copper))
    return {
        gold: Math.floor(amount / COPPER_PER_GOLD),
        silver: Math.floor((amount % COPPER_PER_GOLD) / COPPER_PER_SILVER),
        copper: amount % COPPER_PER_SILVER,
    }
}
