<script setup lang="ts">
import type { ChartData, ChartOptions } from 'chart.js'
import { computed } from 'vue'
import { Bar, Line } from 'vue-chartjs'

import '@/plugins/charts'
import { useChartColors } from '@/composables/useChartColors'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { useMoneyText } from '@/composables/useMoneyText'
import { FACTIONS } from '@/utils/faction'
import { formatCount } from '@/utils/number'
import type { HistorySeries } from '@/utils/history'

/**
 * Three lines (prices, shown as gold, silver and copper) or three bar series (estimated units
 * sold) over the shared time axis. The chart is drawn for sight only: the numbers are given as
 * text next to it (`HistorySummary`). Colours come from the active theme.
 */
const props = defineProps<{
    kind: 'price' | 'sold'
    series: HistorySeries
    /** Show the time of day on the axis (per scan ranges) and not only the date. */
    withTime: boolean
}>()

const colors = useChartColors()
const factionLabel = useFactionLabel()
const moneyText = useMoneyText()

const stamp = computed(
    () =>
        new Intl.DateTimeFormat(undefined, {
            dateStyle: 'medium',
            ...(props.withTime ? { timeStyle: 'short' as const } : {}),
        }),
)
const axisStamp = computed(
    () =>
        new Intl.DateTimeFormat(
            undefined,
            props.withTime
                ? { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }
                : { day: 'numeric', month: 'short' },
        ),
)

function valueText(value: number): string {
    return props.kind === 'price' ? moneyText(value) : formatCount(value)
}

const labels = computed(() => props.series.times.map((time) => axisStamp.value.format(time)))
const column = (faction: (typeof FACTIONS)[number]): (number | null)[] =>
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
        backgroundColor: colors.value.factions[faction],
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
                    callbacks: {
                        title: (items) => {
                            const time = props.series.times[items[0]?.dataIndex ?? -1]
                            return time === undefined ? '' : stamp.value.format(time)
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
