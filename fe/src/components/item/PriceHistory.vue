<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useHistory } from '@/api/hooks/history'
import type { Faction } from '@/api/types'
import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import FactionChip from '@/components/common/FactionChip.vue'
import { useHistoryMetric } from '@/composables/useHistoryMetric'
import { useHistoryRange } from '@/composables/useHistoryRange'
import { FACTIONS } from '@/utils/faction'
import { buildHistorySeries, HISTORY_RANGES, type PriceMetric } from '@/utils/history'

import HistoryChart from './HistoryChart.vue'
import HistorySummary from './HistorySummary.vue'
import SoldSummary from './SoldSummary.vue'

/**
 * The price history of one item variant in the three auction houses: a price line chart (lowest or
 * median price) and a bar chart of the estimated units sold. Each faction loads on its own, so one
 * failing does not hide the others.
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

const histories = {
    alliance: useHistory(
        () => props.houses.alliance,
        () => props.itemId,
        () => props.variant,
        range,
    ),
    horde: useHistory(
        () => props.houses.horde,
        () => props.itemId,
        () => props.variant,
        range,
    ),
    neutral: useHistory(
        () => props.houses.neutral,
        () => props.itemId,
        () => props.variant,
        range,
    ),
}

const series = computed(() =>
    buildHistorySeries(
        {
            alliance: histories.alliance.data.value?.points,
            horde: histories.horde.data.value?.points,
            neutral: histories.neutral.data.value?.points,
        },
        metric.value,
    ),
)
const failed = computed(() => FACTIONS.filter((faction) => histories[faction].error.value !== null))
const loading = computed(() => FACTIONS.some((faction) => histories[faction].isFetching.value))
const noData = computed(() => !loading.value && failed.value.length === 0 && series.value.times.length === 0)
const hasSold = computed(() => FACTIONS.some((faction) => series.value.sold[faction].some((value) => value !== null)))
// The axis follows the points on screen, which are still the previous range's while a new one loads.
// Houses that disagree for a moment get dates only; the time of day shows only when every series
// on screen is intraday.
const withTime = computed(() => {
    const shown = FACTIONS.flatMap((faction) => histories[faction].data.value?.range ?? [])
    return shown.length > 0 && shown.every((shownRange) => shownRange === 'day' || shownRange === 'week')
})

function chooseRange(next: string | null): void {
    const found = HISTORY_RANGES.find((candidate) => candidate === next)
    if (found !== undefined) void setRange(found)
}
function chooseMetric(next: PriceMetric | null): void {
    if (next !== null) void setMetric(next)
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
                <v-btn value="min">{{ t('item.history.min') }}</v-btn>
                <v-btn value="median">{{ t('item.history.median') }}</v-btn>
            </v-btn-toggle>
        </div>
        <v-progress-linear v-if="loading" indeterminate height="2" color="primary" />
        <div v-for="faction in failed" :key="faction" class="mb-2">
            <FactionChip :faction="faction" />
            <ApiErrorAlert :error="histories[faction].error.value" @retry="histories[faction].refetch()" />
        </div>
        <p v-if="noData" class="text-body-2 text-medium-emphasis py-4">{{ t('item.history.empty') }}</p>
        <div
            v-else-if="series.times.length > 0"
            class="history-charts"
            :class="{ 'history-charts--busy': loading }"
            :aria-busy="loading"
        >
            <HistoryChart kind="price" :series="series" :with-time="withTime" />
            <h3 class="text-subtitle-2 mt-4 mb-1">{{ t('item.history.soldTitle') }}</h3>
            <template v-if="hasSold">
                <HistoryChart kind="sold" :series="series" :with-time="withTime" :now="now" />
                <SoldSummary :series="series" :now="now" />
            </template>
            <p v-else class="text-body-2 text-medium-emphasis">{{ t('item.history.soldPerDayOnly') }}</p>
            <HistorySummary :series="series" :metric="metric" />
        </div>
    </section>
</template>

<style scoped>
.history-charts {
    transition: opacity 0.15s;
}
/* The previous range stays visible, dimmed, until the new points arrive. */
.history-charts--busy {
    opacity: 0.5;
}
</style>
