<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { formatMoney } from '@/utils/money'

const props = defineProps<{ copper: number }>()
const { t } = useI18n()

type Unit = 'gold' | 'silver' | 'copper'

/** Leading zero units are omitted; copper always shows. */
const parts = computed(() => {
    if (!Number.isFinite(props.copper)) return []
    const money = formatMoney(props.copper)
    const units: Unit[] =
        money.gold > 0 ? ['gold', 'silver', 'copper'] : money.silver > 0 ? ['silver', 'copper'] : ['copper']
    return units.map((unit, index) => ({
        unit,
        text: `${index === 0 && props.copper < 0 ? '-' : ''}${String(money[unit])}${t(`money.${unit}`)}`,
    }))
})
</script>

<template>
    <span v-if="!Number.isFinite(copper)" class="text-medium-emphasis">—</span>
    <span v-else class="money tabular nowrap">
        <template v-for="(part, index) in parts" :key="part.unit">
            <template v-if="index > 0">{{ ' ' }}</template><span :class="`money__${part.unit}`">{{ part.text }}</span>
        </template>
    </span>
</template>

<style scoped>
.money__gold {
    color: rgb(var(--v-theme-money-gold));
}
.money__silver {
    color: rgb(var(--v-theme-money-silver));
}
.money__copper {
    color: rgb(var(--v-theme-money-copper));
}
</style>
