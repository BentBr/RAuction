/** The three auction houses of a ruleset (the contract's `Faction`), in the order they are shown. */
export const FACTIONS = ['alliance', 'horde', 'neutral'] as const

export type FactionKey = (typeof FACTIONS)[number]

/** The faction a query value names, or `null` for anything else. */
export function parseFaction(value: string | null | (string | null)[] | undefined): FactionKey | null {
    const raw = Array.isArray(value) ? value[0] : value
    return FACTIONS.find((faction) => faction === raw) ?? null
}

/**
 * The factions a comma-separated query value names, in the fixed order of `FACTIONS` without
 * repeats; unknown names are dropped, and a value that names none selects all three.
 */
export function parseFactionList(value: string | null | (string | null)[] | undefined): FactionKey[] {
    const raw = Array.isArray(value) ? value[0] : value
    const named = typeof raw === 'string' ? raw.split(',') : []
    const selected = FACTIONS.filter((faction) => named.includes(faction))
    return selected.length === 0 ? [...FACTIONS] : selected
}

/** The query value of a selection, or `null` when it is all three (the default is not written). */
export function factionListParam(selected: readonly FactionKey[]): string | null {
    const ordered = FACTIONS.filter((faction) => selected.includes(faction))
    return ordered.length === 0 || ordered.length === FACTIONS.length ? null : ordered.join(',')
}
