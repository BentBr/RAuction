<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFactionHistories } from '@/api/hooks/history'
import type { Faction } from '@/api/types'
import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import FactionChip from '@/components/common/FactionChip.vue'
import { useUtcToday } from '@/composables/useNow'
import { FACTIONS } from '@/utils/faction'
import { buildHistorySeries, type HistoryRangeName, lastUtcDays, soldHistoryPlan } from '@/utils/history'

import HistoryChart from './HistoryChart.vue'
import SoldSummary from './SoldSummary.vue'

/**
 * The estimated units sold per UTC day of one item variant in the three auction houses, on a day
 * axis of its own and independent of the price chart. Only daily points carry sales, so a per-scan
 * range (day, week) reads the month of daily points and shows its last days; a daily range shows
 * its own points. Each faction loads on its own, so one failing does not hide the others. A
 * per-scan range's request is this block's own: its progress and its errors show here, said to
 * concern the sales. A daily range's request is the one the price chart makes, whose progress and
 * errors show there once. "No sales" is said only when no faction failed.
 */
const props = defineProps<{
    itemId: number
    variant: string
    houses: Record<Faction, number | null>
    range: HistoryRangeName
    now?: number | undefined
}>()
const { t } = useI18n()
const headingId = useId()
const plan = computed(() => soldHistoryPlan(props.range))
const histories = useFactionHistories(
    () => props.houses,
    () => props.itemId,
    () => props.variant,
    () => plan.value.range,
)
const today = useUtcToday(() => props.now)

function points(faction: Faction) {
    const list = histories[faction].data.value?.points
    const days = plan.value.days
    return list === undefined || days === null ? list : lastUtcDays(list, days, today.value)
}
const series = computed(() =>
    buildHistorySeries({ alliance: points('alliance'), horde: points('horde'), neutral: points('neutral') }, 'min'),
)
const hasSold = computed(() => FACTIONS.some((faction) => series.value.sold[faction].some((value) => value !== null)))
const ownRequest = computed(() => plan.value.days !== null)
const fetching = computed(() => FACTIONS.some((faction) => histories[faction].isFetching.value))
const errored = computed(() => FACTIONS.filter((faction) => histories[faction].error.value !== null))
const failed = computed(() => (ownRequest.value ? errored.value : []))
</script>

<template>
    <section class="sold-history" :aria-labelledby="headingId" :aria-busy="fetching">
        <h3 :id="headingId" class="text-subtitle-2 mt-4 mb-1">{{ t('item.history.soldTitle') }}</h3>
        <v-progress-linear v-if="ownRequest && fetching" indeterminate height="2" color="primary" />
        <div v-for="faction in failed" :key="faction" class="mb-2">
            <FactionChip :faction="faction" />
            <span class="text-body-2 ms-2">{{ t('item.history.soldFailed') }}</span>
            <ApiErrorAlert :error="histories[faction].error.value" @retry="histories[faction].refetch()" />
        </div>
        <template v-if="hasSold">
            <HistoryChart kind="sold" :series="series" :with-time="false" :now="now" />
            <SoldSummary :series="series" :now="now" />
        </template>
        <p v-else-if="!fetching && errored.length === 0" class="text-body-2 text-medium-emphasis">
            {{ t('item.history.noSold') }}
        </p>
    </section>
</template>
