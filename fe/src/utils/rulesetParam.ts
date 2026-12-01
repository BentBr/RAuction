import type { LocationQuery } from 'vue-router'

/** The query key that carries the chosen game ruleset on every ruleset page. */
export const RULESET_QUERY = 'ruleset'

/** The ruleset key the address names: a single text value, else `null` (absent or repeated). */
export function rulesetParam(query: LocationQuery): string | null {
    const raw = query[RULESET_QUERY]
    return typeof raw === 'string' ? raw : null
}
