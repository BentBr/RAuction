<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFactionLabel } from '@/composables/useFactionLabel'
import { useMoneyText } from '@/composables/useMoneyText'
import { FACTIONS } from '@/utils/faction'
import { type HistorySeries, type PriceMetric, summarizePrices } from '@/utils/history'

/** The lowest and the latest value of the price shown (lowest or median price) per faction, as a table for assistive technology. */
const props = defineProps<{ series: HistorySeries; metric: PriceMetric }>()
const { t } = useI18n()
const factionLabel = useFactionLabel()
const moneyText = useMoneyText()

const rows = computed(() =>
    FACTIONS.map((faction) => {
        const prices = summarizePrices(props.series.price[faction])
        return {
            faction,
            prices: prices === null ? null : { lowest: moneyText(prices.lowest), latest: moneyText(prices.latest) },
        }
    }),
)
</script>

<template>
    <!-- A table ignores the clipping of `visually-hidden`, so the wrapper is clipped, not the table. -->
    <div class="visually-hidden">
        <table>
            <caption>
                {{
                    t('item.history.summary', { metric: t(`item.history.metricName.${metric}`) })
                }}
            </caption>
            <thead>
                <tr>
                    <th scope="col">{{ t('item.history.faction') }}</th>
                    <th scope="col">{{ t('item.history.lowest') }}</th>
                    <th scope="col">{{ t('item.history.latest') }}</th>
                </tr>
            </thead>
            <tbody>
                <tr v-for="row in rows" :key="row.faction">
                    <th scope="row">{{ factionLabel.name(row.faction) }}</th>
                    <template v-if="row.prices">
                        <td>{{ row.prices.lowest }}</td>
                        <td>{{ row.prices.latest }}</td>
                    </template>
                    <td v-else colspan="2">{{ t('item.history.noPrices') }}</td>
                </tr>
            </tbody>
        </table>
    </div>
</template>
