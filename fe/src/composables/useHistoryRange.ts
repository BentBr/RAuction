import { computed } from 'vue'
import { useRoute } from 'vue-router'

import { DEFAULT_RANGE, HISTORY_RANGES, type HistoryRangeName } from '@/utils/history'
import { parseChoiceParam } from '@/utils/query'

import { useQueryPatch, withoutKeys } from './useQueryPatch'

/** How far back a price history reaches, kept in the URL (`?range=month`); junk falls back to a week. */
export function useHistoryRange() {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()

    const range = computed<HistoryRangeName>(
        () => parseChoiceParam(route.query['range'], HISTORY_RANGES) ?? DEFAULT_RANGE,
    )

    function setRange(next: HistoryRangeName): Promise<void> {
        return replaceQuery((latest) => ({
            ...withoutKeys(latest, ['range']),
            ...(next === DEFAULT_RANGE ? {} : { range: next }),
        }))
    }

    return { range, setRange }
}
