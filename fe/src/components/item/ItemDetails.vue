<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useDisplay } from 'vuetify'

import ItemTooltipPanel from '@/components/common/ItemTooltipPanel.vue'
import type { MaybeVariantLabel } from '@/utils/variants'

/**
 * The item's tooltip shown in place, for the chosen variant, without needing a hover. On a narrow
 * screen it starts collapsed behind a button so the prices come first, and asks nothing until opened.
 */
defineProps<{
    itemId: number
    name: string
    quality: string | null
    variantLabel?: MaybeVariantLabel | undefined
}>()
const { t } = useI18n()
const { mdAndUp } = useDisplay()
const headingId = useId()
const panelId = useId()
const opened = ref(false)
const shown = computed(() => mdAndUp.value || opened.value)
</script>

<template>
    <section class="item-details" :aria-labelledby="headingId">
        <div class="d-flex align-center justify-space-between ga-2 mb-2">
            <h2 :id="headingId" class="text-subtitle-1 mb-0">{{ t('tooltip.panelTitle') }}</h2>
            <v-btn
                v-if="!mdAndUp"
                class="item-details__toggle"
                size="small"
                :aria-expanded="shown"
                :aria-controls="panelId"
                @click="opened = !opened"
            >
                {{ t(shown ? 'tooltip.hideDetails' : 'tooltip.showDetails') }}
            </v-btn>
        </div>
        <div :id="panelId">
            <ItemTooltipPanel
                v-if="shown"
                :item-id="itemId"
                :name="name"
                :quality="quality"
                :variant-label="variantLabel"
            />
        </div>
    </section>
</template>
