import { type DealDefaults, dealSettingsToApi, type DealSettings, validateDealSettings } from '@/utils/dealSettings'

import type { Faction, RulesetDealQuery } from './types'

/**
 * The API query of the faction, settings and paging, or `null` while a setting is invalid so no
 * request is sent (the days fields are also compared with the server defaults once known). Unset
 * settings are left out: the server's default applies.
 */
export function toDealQuery(
    faction: Faction | null,
    settings: DealSettings,
    page: number,
    size: number,
    defaults: DealDefaults | null = null,
): RulesetDealQuery | null {
    if (Object.keys(validateDealSettings(settings, defaults)).length > 0) return null
    return { ...(faction !== null ? { faction } : {}), ...dealSettingsToApi(settings), page, size }
}
