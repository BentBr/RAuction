import { useI18n } from 'vue-i18n'

import type { Faction } from '@/api/types'

/** How a faction's auction house reads: its name and the three cities it stands in. */
export function useFactionLabel() {
    const { t } = useI18n()
    return {
        name: (faction: Faction): string => t(`faction.${faction}.name`),
        cities: (faction: Faction): string => t(`faction.${faction}.cities`),
    }
}
