import { factionListParam } from '@/utils/faction'
import { type ItemFilters, levelRangeInvalid, priceRangeInvalid } from '@/utils/itemFilters'

import type { RulesetItemQuery } from './types'

/** The API query of the filters and paging, or `null` when a minimum is above its maximum. */
export function toApiQuery(filters: ItemFilters, page: number, size: number): RulesetItemQuery | null {
    if (levelRangeInvalid(filters) || priceRangeInvalid(filters)) return null
    const factions = factionListParam(filters.factions)
    return {
        ...(filters.search !== '' ? { search: filters.search } : {}),
        ...(filters.classId !== null ? { class: filters.classId } : {}),
        ...(filters.subclassId !== null ? { subclass: filters.subclassId } : {}),
        ...(filters.quality !== null ? { quality: filters.quality } : {}),
        ...(filters.levelMin !== null ? { level_min: filters.levelMin } : {}),
        ...(filters.levelMax !== null ? { level_max: filters.levelMax } : {}),
        ...(filters.priceMin !== null ? { price_min: filters.priceMin } : {}),
        ...(filters.priceMax !== null ? { price_max: filters.priceMax } : {}),
        listed_only: filters.listedOnly,
        ...(factions !== null ? { factions } : {}),
        ...(filters.sort !== null ? { sort: filters.sort, desc: filters.desc } : {}),
        page,
        size,
    }
}
