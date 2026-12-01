<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { moneyParts } from '@/utils/money'

const props = defineProps<{ copper: number }>()
const { t } = useI18n()

/** Leading zero units are omitted; copper always shows. */
const parts = computed(() =>
    moneyParts(props.copper, { gold: t('money.gold'), silver: t('money.silver'), copper: t('money.copper') }),
)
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
