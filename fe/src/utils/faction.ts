/** The three auction houses of a ruleset, in the order they are shown. */
export const FACTIONS = ['alliance', 'horde', 'neutral'] as const

export type FactionKey = (typeof FACTIONS)[number]

/** The faction a query value names, or `null` for anything else. */
export function parseFaction(value: string | null | (string | null)[] | undefined): FactionKey | null {
    const raw = Array.isArray(value) ? value[0] : value
    return FACTIONS.find((faction) => faction === raw) ?? null
}
