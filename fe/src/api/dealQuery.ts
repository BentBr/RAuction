import { dealSettingsToApi, type DealSettings, validateDealSettings } from '@/utils/dealSettings'

import type { Faction, RulesetDealQuery } from './types'

/**
 * The API query of the faction, settings and paging, or `null` while a setting is invalid so no
 * request is sent. Unset settings are left out: the server's default applies.
 */
export function toDealQuery(
    faction: Faction | null,
    settings: DealSettings,
    page: number,
    size: number,
): RulesetDealQuery | null {
    if (Object.keys(validateDealSettings(settings)).length > 0) return null
    return { ...(faction !== null ? { faction } : {}), ...dealSettingsToApi(settings), page, size }
}
