import type { HistoryRange } from '@/api/types'
import { DEFAULT_RANGE, HISTORY_RANGES } from '@/utils/history'

import { useChoiceParam } from './useChoiceParam'

/** How far back a price history reaches, kept in the URL (`?range=month`); junk falls back to a week. */
export function useHistoryRange() {
    const { value: range, set: setRange } = useChoiceParam<HistoryRange>('range', HISTORY_RANGES, DEFAULT_RANGE)
    return { range, setRange }
}
