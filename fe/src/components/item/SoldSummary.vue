<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useUtcToday } from '@/composables/useNow'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'
import { type HistorySeries, historyFormats, isCurrentUtcDay } from '@/utils/history'
import { formatCount } from '@/utils/number'

/** The estimated units sold per day and faction as a table for assistive technology; the current day reads "today so far". */
const props = defineProps<{ series: HistorySeries; now?: number | undefined }>()
const NO_FIGURE = '\u2014'
const { t } = useI18n()
const factionLabel = useFactionLabel()
const today = useUtcToday(() => props.now)

const rows = computed(() => {
    const format = historyFormats(false).tooltip
    return props.series.times.map((time, index) => ({
        time,
        day: format.format(time),
        partial: isCurrentUtcDay(time, today.value),
        sold: FACTIONS.map((faction) => {
            const value = props.series.sold[faction][index]
            return value === null || value === undefined ? NO_FIGURE : formatCount(value)
        }),
    }))
})
</script>

<template>
    <div class="visually-hidden">
        <table>
            <caption>
                {{
                    t('item.history.soldSummary')
                }}
            </caption>
            <thead>
                <tr>
                    <th scope="col">{{ t('item.history.day') }}</th>
                    <th v-for="faction in FACTIONS" :key="faction" scope="col">{{ factionLabel.name(faction) }}</th>
                </tr>
            </thead>
            <tbody>
                <tr v-for="row in rows" :key="row.time">
                    <th scope="row">{{ row.partial ? `${row.day} (${t('item.history.todaySoFar')})` : row.day }}</th>
                    <td v-for="(sold, index) in row.sold" :key="index">{{ sold }}</td>
                </tr>
            </tbody>
        </table>
    </div>
</template>
