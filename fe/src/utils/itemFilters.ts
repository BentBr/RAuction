import { factionListParam, FACTIONS, type FactionKey, parseFactionList } from './faction'
import { FILTER_QUALITIES, type FilterQuality } from './quality'
import { parseBoolParam, parseChoiceParam, parseOptionalInt } from './query'

/** The columns the ruleset item list can be sorted by (the contract's `RulesetSortColumn`). */
export const SORT_COLUMNS = [
    'name',
    'price_alliance',
    'price_horde',
    'price_neutral',
    'price',
    'spread',
    'quantity',
    'sold_per_day',
] as const

type RulesetSortColumn = (typeof SORT_COLUMNS)[number]

/** The sort column of each faction's own price. */
export const FACTION_SORT = {
    alliance: 'price_alliance',
    horde: 'price_horde',
    neutral: 'price_neutral',
} as const satisfies Record<FactionKey, RulesetSortColumn>

export const MAX_SEARCH_LENGTH = 100
export const MAX_LEVEL = 100
const MAX_COPPER_DIGITS = 15

/** The filters of the item list, as the URL carries them. Absent means the default. */
export interface ItemFilters {
    search: string
    classId: number | null
    subclassId: number | null
    quality: FilterQuality | null
    levelMin: number | null
    levelMax: number | null
    priceMin: number | null
    priceMax: number | null
    listedOnly: boolean
    /** The houses that count; all three unless the user narrowed it, never empty. */
    factions: readonly FactionKey[]
    sort: RulesetSortColumn | null
    desc: boolean
}

type QueryValue = string | null | (string | null)[] | undefined
type QueryLike = Record<string, QueryValue>

/** Every query key the filters own. */
export const FILTER_QUERY_KEYS = [
    'search',
    'class',
    'subclass',
    'quality',
    'level_min',
    'level_max',
    'price_min',
    'price_max',
    'listed_only',
    'factions',
    'sort',
    'desc',
] as const

export const DEFAULT_FILTERS: ItemFilters = {
    search: '',
    classId: null,
    subclassId: null,
    quality: null,
    levelMin: null,
    levelMax: null,
    priceMin: null,
    priceMax: null,
    listedOnly: true,
    factions: FACTIONS,
    sort: null,
    desc: false,
}

/**
 * Whether a sort can apply to the selected houses: the price of a house that is not selected is not
 * shown, and with one house the spread (a difference between houses) is empty everywhere. The
 * default sort applies instead.
 */
export function sortAvailable(sort: RulesetSortColumn | null, factions: readonly FactionKey[]): boolean {
    if (sort === null) return true
    if (sort === 'spread') return factions.length > 1
    return !FACTIONS.some((faction) => FACTION_SORT[faction] === sort && !factions.includes(faction))
}

/** A search text as it is sent: trimmed and cut to the longest length the API accepts. */
export function normalizeSearch(value: string): string {
    return value.trim().slice(0, MAX_SEARCH_LENGTH).trim()
}

/** The filters a URL describes; a junk value falls back to its default. A subclass needs a class. */
export function parseItemFilters(query: QueryLike): ItemFilters {
    const raw = Array.isArray(query['search']) ? query['search'][0] : query['search']
    const search = normalizeSearch(typeof raw === 'string' ? raw : '')
    const classId = parseOptionalInt(query['class'], { min: 0 })
    const factions = parseFactionList(query['factions'])
    const parsedSort = parseChoiceParam(query['sort'], SORT_COLUMNS)
    const sort = sortAvailable(parsedSort, factions) ? parsedSort : null
    return {
        search,
        classId,
        subclassId: classId === null ? null : parseOptionalInt(query['subclass'], { min: 0 }),
        quality: parseChoiceParam(query['quality'], FILTER_QUALITIES),
        levelMin: parseOptionalInt(query['level_min'], { min: 0, max: MAX_LEVEL }),
        levelMax: parseOptionalInt(query['level_max'], { min: 0, max: MAX_LEVEL }),
        priceMin: parseOptionalInt(query['price_min'], { min: 0, maxDigits: MAX_COPPER_DIGITS }),
        priceMax: parseOptionalInt(query['price_max'], { min: 0, maxDigits: MAX_COPPER_DIGITS }),
        listedOnly: parseBoolParam(query['listed_only']) ?? true,
        factions,
        sort,
        desc: sort !== null && parseBoolParam(query['desc']) === true,
    }
}

/** The URL query of the filters, leaving out everything that equals its default. */
export function filtersToQuery(filters: ItemFilters): Record<string, string> {
    const query: Record<string, string> = {}
    const put = (key: string, value: number | string | null): void => {
        if (value !== null && value !== '') query[key] = String(value)
    }
    put('search', filters.search)
    put('class', filters.classId)
    put('subclass', filters.classId === null ? null : filters.subclassId)
    put('quality', filters.quality)
    put('level_min', filters.levelMin)
    put('level_max', filters.levelMax)
    put('price_min', filters.priceMin)
    put('price_max', filters.priceMax)
    if (!filters.listedOnly) query['listed_only'] = 'false'
    put('factions', factionListParam(filters.factions))
    const sort = sortAvailable(filters.sort, filters.factions) ? filters.sort : null
    put('sort', sort)
    if (sort !== null && filters.desc) query['desc'] = 'true'
    return query
}

/** True when a filter (not the sort order) differs from its default. */
export function hasActiveFilters(filters: ItemFilters): boolean {
    return (
        filters.search !== '' ||
        filters.classId !== null ||
        filters.quality !== null ||
        filters.levelMin !== null ||
        filters.levelMax !== null ||
        filters.priceMin !== null ||
        filters.priceMax !== null ||
        !filters.listedOnly ||
        factionListParam(filters.factions) !== null
    )
}

/** The minimum price is above the maximum price. */
export function priceRangeInvalid(filters: ItemFilters): boolean {
    return filters.priceMin !== null && filters.priceMax !== null && filters.priceMin > filters.priceMax
}

/** The minimum level is above the maximum level. */
export function levelRangeInvalid(filters: ItemFilters): boolean {
    return filters.levelMin !== null && filters.levelMax !== null && filters.levelMin > filters.levelMax
}
