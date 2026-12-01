import { DEFAULT_RANGE, HISTORY_RANGES, type HistoryRangeName } from '@/utils/history'

import { useChoiceParam } from './useChoiceParam'

/** How far back a price history reaches, kept in the URL (`?range=month`); junk falls back to a week. */
export function useHistoryRange() {
    const { value: range, set: setRange } = useChoiceParam<HistoryRangeName>('range', HISTORY_RANGES, DEFAULT_RANGE)
    return { range, setRange }
}
