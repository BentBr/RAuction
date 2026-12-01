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

export type MoneyUnit = 'gold' | 'silver' | 'copper'

export interface MoneyPart {
    unit: MoneyUnit
    text: string
}

/** The amount in copper made of whole gold, silver and copper. */
export function toCopper(money: Money): number {
    return money.gold * COPPER_PER_GOLD + money.silver * COPPER_PER_SILVER + money.copper
}

/**
 * The parts an amount reads as, with `suffix` after each number: leading zero units are omitted,
 * copper always shows, a negative amount carries its sign on the first part. Empty for a number
 * that is not finite.
 */
export function moneyParts(copper: number, suffix: Record<MoneyUnit, string>): MoneyPart[] {
    if (!Number.isFinite(copper)) return []
    const money = formatMoney(copper)
    const units: MoneyUnit[] =
        money.gold > 0 ? ['gold', 'silver', 'copper'] : money.silver > 0 ? ['silver', 'copper'] : ['copper']
    return units.map((unit, index) => ({
        unit,
        text: `${index === 0 && copper < 0 ? '-' : ''}${String(money[unit])}${suffix[unit]}`,
    }))
}

/** An amount as one text such as `12g 34s 56c`. */
export function moneyText(copper: number, suffix: Record<MoneyUnit, string>): string {
    return moneyParts(copper, suffix)
        .map((part) => part.text)
        .join(' ')
}

/**
 * Characters the price column of the item list reserves: room for the longest realistic price
 * (`999999g 99s 99c`, 15 characters) with a little to spare for the wider letters.
 */
export const PRICE_COLUMN_CH = 17
