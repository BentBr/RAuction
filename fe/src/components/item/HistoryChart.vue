<script setup lang="ts">
import type { ChartData, ChartOptions } from 'chart.js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Bar, Line } from 'vue-chartjs'

import '@/plugins/charts'
import type { Faction } from '@/api/types'
import { useChartColors } from '@/composables/useChartColors'
import { useUtcToday } from '@/composables/useNow'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { useMoneyText } from '@/composables/useMoneyText'
import { FACTIONS } from '@/utils/faction'
import { formatCount } from '@/utils/number'
import { type HistorySeries, historyFormats, isCurrentUtcDay } from '@/utils/history'

/**
 * Three lines (prices, shown as gold, silver and copper) or three bar series (estimated units
 * sold) over the shared time axis. The x axis is categorical: the points are evenly spaced in the
 * order of their timestamps, not in proportion to the time between them. The chart is drawn for
 * sight only: the numbers are given as text next to it (`HistorySummary`). Colours come from the
 * active theme. On the sold chart the bar of the current UTC day is lighter and its tooltip says
 * "today so far", because that day is not over and its figure is still growing.
 */
const props = defineProps<{
    kind: 'price' | 'sold'
    series: HistorySeries
    /** Show the time of day on the axis (per scan ranges) and not only the date. */
    withTime: boolean
    /** The current time in ms, to tell the unfinished day from the finished ones. */
    now?: number | undefined
}>()

const { t } = useI18n()
const colors = useChartColors()
const factionLabel = useFactionLabel()
const moneyText = useMoneyText()
const today = useUtcToday(() => props.now)

const formats = computed(() => historyFormats(props.withTime))

function valueText(value: number): string {
    return props.kind === 'price' ? moneyText(value) : formatCount(value)
}

/** Whether the point at `index` is the sold figure of the UTC day that has not ended. */
function isPartial(index: number): boolean {
    const time = props.series.times[index]
    return props.kind === 'sold' && time !== undefined && isCurrentUtcDay(time, today.value)
}

const labels = computed(() => props.series.times.map((time) => formats.value.axis.format(time)))
const column = (faction: Faction): (number | null)[] =>
    props.kind === 'price' ? props.series.price[faction] : props.series.sold[faction]

const lineData = computed<ChartData<'line'>>(() => ({
    labels: labels.value,
    datasets: FACTIONS.map((faction) => ({
        label: factionLabel.name(faction),
        data: column(faction),
        borderColor: colors.value.factions[faction],
        backgroundColor: colors.value.factions[faction],
        spanGaps: true,
        pointRadius: 2,
        borderWidth: 2,
    })),
}))
const barData = computed<ChartData<'bar'>>(() => ({
    labels: labels.value,
    datasets: FACTIONS.map((faction) => ({
        label: factionLabel.name(faction),
        data: column(faction),
        backgroundColor: props.series.times.map((_, index) =>
            isPartial(index) ? colors.value.partial[faction] : colors.value.factions[faction],
        ),
    })),
}))

const options = computed(
    () =>
        ({
            responsive: true,
            maintainAspectRatio: false,
            interaction: { mode: 'index', intersect: false },
            animation: false,
            plugins: {
                legend: { labels: { color: colors.value.text } },
                tooltip: {
                    // A faction without a point at this time has nothing to say.
                    filter: (item) => item.parsed.y !== null,
                    callbacks: {
                        title: (items) => {
                            const time = props.series.times[items[0]?.dataIndex ?? -1]
                            if (time === undefined) return ''
                            const text = formats.value.tooltip.format(time)
                            return isPartial(items[0]?.dataIndex ?? -1)
                                ? `${text} (${t('item.history.todaySoFar')})`
                                : text
                        },
                        label: (item) =>
                            `${item.dataset.label ?? ''}: ${typeof item.parsed.y === 'number' ? valueText(item.parsed.y) : ''}`,
                    },
                },
            },
            scales: {
                x: {
                    ticks: { color: colors.value.text, maxRotation: 0, autoSkipPadding: 16 },
                    grid: { color: colors.value.grid },
                },
                y: {
                    beginAtZero: props.kind === 'sold',
                    ticks: {
                        color: colors.value.text,
                        precision: 0,
                        callback: (value) => valueText(Number(value)),
                    },
                    grid: { color: colors.value.grid },
                },
            },
        }) satisfies ChartOptions<'line'> & ChartOptions<'bar'>,
)
</script>

<template>
    <div class="history-chart" aria-hidden="true">
        <Line v-if="kind === 'price'" :data="lineData" :options="options" />
        <Bar v-else :data="barData" :options="options" />
    </div>
</template>

<style scoped>
.history-chart {
    position: relative;
    height: 280px;
}
</style>
