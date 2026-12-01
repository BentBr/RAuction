import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { DEFAULT_RANGE, HISTORY_RANGES, type HistoryRangeName } from '@/utils/history'
import { parseChoiceParam } from '@/utils/query'

/** How far back a price history reaches, kept in the URL (`?range=month`); junk falls back to a week. */
export function useHistoryRange() {
    const route = useRoute()
    const router = useRouter()

    const range = computed<HistoryRangeName>(
        () => parseChoiceParam(route.query['range'], HISTORY_RANGES) ?? DEFAULT_RANGE,
    )

    async function setRange(next: HistoryRangeName): Promise<void> {
        const rest = { ...route.query }
        delete rest['range']
        await router.replace({ query: { ...rest, ...(next === DEFAULT_RANGE ? {} : { range: next }) } })
    }

    return { range, setRange }
}
