<script setup lang="ts">
import { computed, reactive } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Faction } from '@/api/types'
import { useHistoryMetric } from '@/composables/useHistoryMetric'
import { useHistoryRange } from '@/composables/useHistoryRange'
import { useItemHistory } from '@/composables/useItemHistory'
import { hasValue, HISTORY_RANGES, PRICE_METRICS } from '@/utils/history'

import HistoryBlock from './HistoryBlock.vue'
import HistoryChart from './HistoryChart.vue'
import HistorySummary from './HistorySummary.vue'
import SoldHistory from './SoldHistory.vue'

/**
 * The history of one item variant in the three auction houses: a line chart of the price (lowest
 * or median) and under it the same chart of the estimated units sold (`SoldHistory`). The one
 * range control drives both, and both stand on the same time axis, so they line up point for
 * point. Prices and sales load and fail on their own, per faction: one missing does not hide the
 * others, and the sold chart shows whatever the state of the prices.
 */
const props = defineProps<{
    itemId: number
    variant: string
    houses: Record<Faction, number | null>
    now?: number | undefined
}>()
const { t } = useI18n()
const { range, setRange } = useHistoryRange()
const { metric, setMetric } = useHistoryMetric()

const { series, perScan, price, sold } = useItemHistory(
    () => props.houses,
    () => props.itemId,
    () => props.variant,
    range,
    metric,
)
const hasPrices = computed(() => hasValue(series.value.price))
// The value axis both charts agree on: the wider of what each needs.
const axisNeeds = reactive({ price: 0, sold: 0 })
const axisWidth = computed(() => Math.max(axisNeeds.price, axisNeeds.sold))

function chooseRange(next: string | null): void {
    const found = HISTORY_RANGES.find((candidate) => candidate === next)
    if (found !== undefined) void setRange(found)
}
function chooseMetric(next: string | null): void {
    const found = PRICE_METRICS.find((candidate) => candidate === next)
    if (found !== undefined) void setMetric(found)
}
</script>

<template>
    <section class="mb-6" :aria-label="t('item.history.title')">
        <h2 class="text-subtitle-1 mb-2">{{ t('item.history.title') }}</h2>
        <div class="d-flex flex-wrap ga-3 mb-2">
            <v-btn-toggle
                :model-value="range"
                mandatory
                density="compact"
                role="group"
                :aria-label="t('item.history.range')"
                @update:model-value="chooseRange"
            >
                <v-btn v-for="candidate in HISTORY_RANGES" :key="candidate" :value="candidate">
                    {{ t(`item.history.ranges.${candidate}`) }}
                </v-btn>
            </v-btn-toggle>
            <v-btn-toggle
                :model-value="metric"
                mandatory
                density="compact"
                role="group"
                :aria-label="t('item.history.metric')"
                @update:model-value="chooseMetric"
            >
                <v-btn v-for="candidate in PRICE_METRICS" :key="candidate" :value="candidate">
                    {{ t(`item.history.metrics.${candidate}`) }}
                </v-btn>
            </v-btn-toggle>
        </div>
        <HistoryBlock
            class="price-history"
            :fetching="price.fetching.value"
            :failures="price.failures.value"
            :failed-text="t('item.history.priceFailed')"
            :has-data="hasPrices"
            :empty-text="t('item.history.empty')"
            @retry="price.retry"
        >
            <HistoryChart
                kind="price"
                :series="series"
                :with-time="perScan"
                :axis-width="axisWidth"
                @axis-width="(width) => (axisNeeds.price = width)"
            />
            <HistorySummary :series="series" :metric="metric" />
        </HistoryBlock>
        <SoldHistory
            :series="series"
            :per-scan="perScan"
            :fetching="sold.fetching.value"
            :failures="sold.failures.value"
            :axis-width="axisWidth"
            :now="now"
            @retry="sold.retry"
            @axis-width="(width) => (axisNeeds.sold = width)"
        />
    </section>
</template>
