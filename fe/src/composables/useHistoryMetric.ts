import { DEFAULT_METRIC, PRICE_METRICS, type PriceMetric } from '@/utils/history'

import { useChoiceParam } from './useChoiceParam'

/** Which price the history shows, kept in the URL (`?metric=median`); the lowest price is the default. */
export function useHistoryMetric() {
    const { value: metric, set: setMetric } = useChoiceParam<PriceMetric>('metric', PRICE_METRICS, DEFAULT_METRIC)
    return { metric, setMetric }
}
