<script setup lang="ts">
import { computed } from 'vue'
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
 * axis of its own. Only daily points carry sales, so a per-scan range (day, week) reads the month
 * of daily points and shows its last days; a daily range shows its own points. Each faction loads
 * on its own, so one failing does not hide the others. For a daily range the request is the one
 * the price chart makes, whose progress and errors are shown there.
 */
const props = defineProps<{
    itemId: number
    variant: string
    houses: Record<Faction, number | null>
    range: HistoryRangeName
    now?: number | undefined
}>()
const { t } = useI18n()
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
const failed = computed(() =>
    ownRequest.value ? FACTIONS.filter((faction) => histories[faction].error.value !== null) : [],
)
</script>

<template>
    <section :aria-label="t('item.history.soldTitle')">
        <h3 class="text-subtitle-2 mt-4 mb-1">{{ t('item.history.soldTitle') }}</h3>
        <v-progress-linear v-if="ownRequest && fetching" indeterminate height="2" color="primary" />
        <div v-for="faction in failed" :key="faction" class="mb-2">
            <FactionChip :faction="faction" />
            <ApiErrorAlert :error="histories[faction].error.value" @retry="histories[faction].refetch()" />
        </div>
        <template v-if="hasSold">
            <HistoryChart kind="sold" :series="series" :with-time="false" :now="now" />
            <SoldSummary :series="series" :now="now" />
        </template>
        <p v-else-if="!fetching && failed.length === 0" class="text-body-2 text-medium-emphasis">
            {{ t('item.history.noSold') }}
        </p>
    </section>
</template>
