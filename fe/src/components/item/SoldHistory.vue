<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Faction } from '@/api/types'
import type { FactionFailure } from '@/composables/useItemHistory'
import { hasValue, type HistorySeries } from '@/utils/history'

import HistoryBlock from './HistoryBlock.vue'
import HistoryChart from './HistoryChart.vue'
import SoldSummary from './SoldSummary.vue'

/**
 * The estimated units sold of one item variant in the three auction houses: the same line chart
 * as the prices, on the same time axis and for the same range. Its heading says what a point is:
 * the units sold in one scan, or on one UTC day. The sales are requests of their own, so their
 * progress and their errors show here, said to concern the sales. A variant that was listed
 * without a sale has points of zero: "no sales" is said when no point is above zero, nothing is
 * loading and no faction failed.
 */
const props = defineProps<{
    series: HistorySeries
    /** Whether a point is one scan and not one UTC day. */
    perScan: boolean
    fetching: boolean
    failures: FactionFailure[]
    /** The width of the value axis the two charts of the history agree on. */
    axisWidth: number
    now?: number | undefined
}>()
const emit = defineEmits<{ retry: [faction: Faction]; 'axis-width': [width: number] }>()
const { t } = useI18n()
const headingId = useId()
const hasSold = computed(() => hasValue(props.series.sold, (units) => units > 0))
</script>

<template>
    <section class="sold-history" :aria-labelledby="headingId" :aria-busy="fetching">
        <h3 :id="headingId" class="text-subtitle-2 mt-4 mb-1">
            {{ t(perScan ? 'item.history.soldPerScanTitle' : 'item.history.soldPerDayTitle') }}
        </h3>
        <HistoryBlock
            :fetching="fetching"
            :failures="failures"
            :failed-text="t('item.history.soldFailed')"
            :has-data="hasSold"
            :empty-text="t('item.history.noSold')"
            @retry="(faction) => emit('retry', faction)"
        >
            <HistoryChart
                kind="sold"
                :series="series"
                :with-time="perScan"
                :axis-width="axisWidth"
                :now="now"
                @axis-width="(width) => emit('axis-width', width)"
            />
            <SoldSummary :series="series" :per-day="!perScan" :now="now" />
        </HistoryBlock>
    </section>
</template>
