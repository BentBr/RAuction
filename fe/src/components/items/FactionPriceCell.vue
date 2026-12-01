<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import type { FactionFigures } from '@/api/types'
import MoneyText from '@/components/common/MoneyText.vue'
import { formatCount } from '@/utils/number'

/** The lowest price of one faction with its listed units and estimated sales per day below; a dash when it is not listed. */
defineProps<{ figures: FactionFigures; emphasised?: boolean }>()
const { t } = useI18n()
</script>

<template>
    <div class="price-cell">
        <span v-if="figures.min_price === null" class="text-medium-emphasis">—</span>
        <MoneyText
            v-else
            :copper="figures.min_price"
            :class="{ 'price-cell__best font-weight-bold': emphasised }"
            :data-best="emphasised ? 'true' : undefined"
        />
        <div class="text-caption text-medium-emphasis nowrap">
            {{
                t('items.cellDetail', {
                    quantity: formatCount(figures.quantity),
                    sold: formatCount(figures.estimated_sold_per_day),
                })
            }}
            <span class="visually-hidden">{{ t('items.estimated') }}</span>
        </div>
    </div>
</template>

<style scoped>
.price-cell__best :deep(span) {
    color: rgb(var(--v-theme-success));
}
</style>
