import { type DealDefaults, dealSettingsToApi, type DealSettings, validateDealSettings } from '@/utils/dealSettings'

import type { Faction, RulesetDealQuery } from './types'

/** What narrows the deals besides the settings: the house and the item category. */
export interface DealSelection {
    faction: Faction | null
    classId: number | null
    /** Only meaningful with a class: the API rejects a subclass without one. */
    subclassId: number | null
}

/**
 * The API query of the selection, settings and paging, or `null` while a setting is invalid so no
 * request is sent (the days fields are also compared with the server defaults once known). Unset
 * settings are left out: the server's default (or no limit) applies.
 */
export function toDealQuery(
    selection: DealSelection,
    settings: DealSettings,
    page: number,
    size: number,
    defaults: DealDefaults | null = null,
): RulesetDealQuery | null {
    if (Object.keys(validateDealSettings(settings, defaults)).length > 0) return null
    const { faction, classId, subclassId } = selection
    return {
        ...(faction !== null ? { faction } : {}),
        ...(classId !== null ? { class: classId } : {}),
        ...(classId !== null && subclassId !== null ? { subclass: subclassId } : {}),
        ...dealSettingsToApi(settings),
        page,
        size,
    }
}
