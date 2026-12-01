<script setup lang="ts">
import { useId } from 'vue'
import { useI18n } from 'vue-i18n'

import ItemTooltipPanel from '@/components/common/ItemTooltipPanel.vue'
import type { MaybeVariantLabel } from '@/utils/variants'

/** The item's tooltip shown in place, for the chosen variant, without needing a hover. */
defineProps<{
    itemId: number
    name: string
    quality: string | null
    variantLabel?: MaybeVariantLabel | undefined
}>()
const { t } = useI18n()
const headingId = useId()
</script>

<template>
    <v-card class="item-details pa-4" variant="outlined" tag="section" :aria-labelledby="headingId">
        <h2 :id="headingId" class="text-subtitle-1 mb-3">{{ t('tooltip.panelTitle') }}</h2>
        <ItemTooltipPanel :item-id="itemId" :name="name" :quality="quality" :variant-label="variantLabel" />
    </v-card>
</template>
