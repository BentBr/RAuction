<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { formatMoney, type MoneyUnit } from '@/utils/money'

/**
 * An amount of copper as gold, silver and copper, each number before a small drawn coin. Parts that
 * are zero are left out, zero itself shows as copper. The coins are decorative; the text read aloud
 * is "11 gold 65 silver 33 copper".
 */
const props = defineProps<{ copper: number }>()
const { t } = useI18n()

const parts = computed(() => {
    const money = formatMoney(props.copper)
    const all: { unit: MoneyUnit; count: number }[] = [
        { unit: 'gold', count: money.gold },
        { unit: 'silver', count: money.silver },
        { unit: 'copper', count: money.copper },
    ]
    const used = all.filter(({ count }) => count > 0)
    return used.length > 0 ? used : all.slice(2)
})
const spoken = computed(() => parts.value.map(({ unit, count }) => t(`tooltip.amount.${unit}`, { count })).join(' '))
</script>

<template>
    <span class="coin-amount">
        <span class="visually-hidden">{{ spoken }}</span>
        <span class="coin-amount__visual" aria-hidden="true">
            <template v-for="({ unit, count }, index) in parts" :key="unit">
                <template v-if="index > 0">{{ ' ' }}</template>{{ count }}<span class="coin" :class="`coin--${unit}`" />
            </template>
        </span>
    </span>
</template>

<style scoped>
.coin-amount__visual {
    white-space: nowrap;
}
.coin {
    display: inline-block;
    width: 0.8em;
    height: 0.8em;
    margin-left: 2px;
    vertical-align: -0.05em;
    border-radius: 50%;
    background: rgb(var(--coin));
    box-shadow: inset 0 0 0 1.5px color-mix(in srgb, rgb(var(--coin)) 55%, rgb(var(--v-theme-tooltip-surface)));
}
.coin--gold {
    --coin: var(--v-theme-tooltip-coin-gold);
}
.coin--silver {
    --coin: var(--v-theme-tooltip-coin-silver);
}
.coin--copper {
    --coin: var(--v-theme-tooltip-coin-copper);
}
</style>
