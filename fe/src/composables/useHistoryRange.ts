import type { HistoryRange } from '@/api/types'
import { DEFAULT_RANGE, HISTORY_RANGES } from '@/utils/history'

import { useChoiceParam } from './useChoiceParam'

/**
 * How far back the price history and the sales history reach, kept in the URL (`?range=all`). Junk
 * and a range that is no longer offered (`month`, `quarter`) fall back to a week.
 */
export function useHistoryRange() {
    const { value: range, set: setRange } = useChoiceParam<HistoryRange>('range', HISTORY_RANGES, DEFAULT_RANGE)
    return { range, setRange }
}
