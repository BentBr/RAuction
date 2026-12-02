<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useUtcToday } from '@/composables/useNow'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'
import { type HistorySeries, historyFormats, isCurrentUtcDay, sumColumn } from '@/utils/history'
import { formatCount } from '@/utils/number'

/**
 * The estimated units sold per faction as a table for assistive technology. Points per scan are too
 * many to list: the table is then one row, the total of each faction over the range on screen.
 * When a point is a UTC day, there is a row per day under a "Period" column, the current day
 * reading "today so far", and the totals follow as the footer.
 */
const props = defineProps<{ series: HistorySeries; perDay: boolean; now?: number | undefined }>()
const NO_FIGURE = '—'
const { t } = useI18n()
const factionLabel = useFactionLabel()
const today = useUtcToday(() => props.now)
const countText = (value: number | null | undefined): string =>
    value === null || value === undefined ? NO_FIGURE : formatCount(value)

const days = computed(() => {
    if (!props.perDay) return []
    const format = historyFormats(false).tooltip
    return props.series.times.map((time, index) => ({
        time,
        label: isCurrentUtcDay(time, today.value)
            ? `${format.format(time)} (${t('item.history.todaySoFar')})`
            : format.format(time),
        sold: FACTIONS.map((faction) => countText(props.series.sold[faction][index])),
    }))
})
const totals = computed(() => FACTIONS.map((faction) => countText(sumColumn(props.series.sold[faction]))))
</script>

<template>
    <!-- A table ignores the clipping of `visually-hidden`, so the wrapper is clipped, not the table. -->
    <div class="visually-hidden">
        <table>
            <caption>
                {{
                    t('item.history.soldSummary')
                }}
            </caption>
            <thead>
                <tr>
                    <th v-if="days.length > 0" scope="col">{{ t('item.history.period') }}</th>
                    <th v-for="faction in FACTIONS" :key="faction" scope="col">{{ factionLabel.name(faction) }}</th>
                </tr>
            </thead>
            <tbody v-if="days.length > 0">
                <tr v-for="day in days" :key="day.time">
                    <th scope="row">{{ day.label }}</th>
                    <td v-for="(sold, index) in day.sold" :key="index">{{ sold }}</td>
                </tr>
            </tbody>
            <component :is="days.length > 0 ? 'tfoot' : 'tbody'">
                <tr>
                    <th v-if="days.length > 0" scope="row">{{ t('item.history.soldTotal') }}</th>
                    <td v-for="(total, index) in totals" :key="index">{{ total }}</td>
                </tr>
            </component>
        </table>
    </div>
</template>
