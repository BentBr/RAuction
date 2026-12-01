<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useItemTooltip } from '@/api/hooks/itemTooltip'
import ItemTooltip from '@/components/common/ItemTooltip.vue'
import { qualityVar } from '@/utils/quality'
import { tooltipTitle } from '@/utils/tooltip'
import type { MaybeVariantLabel } from '@/utils/variants'

/**
 * The tooltip of one item with its own request: the name and a thin progress bar while it loads, a
 * short muted message when it fails (never the page's error alert: a missing tooltip is not an
 * error of the page), the card when it is there. The request waits until `enabled`.
 */
const props = withDefaults(
    defineProps<{
        itemId: number
        name: string
        quality: string | null
        variantLabel?: MaybeVariantLabel | undefined
        enabled?: boolean
    }>(),
    { enabled: true, variantLabel: undefined },
)
const { t } = useI18n()
const query = useItemTooltip(
    () => props.itemId,
    () => props.enabled,
)
const title = computed(() => tooltipTitle(props.name, props.variantLabel))
</script>

<template>
    <ItemTooltip v-if="query.data.value" :item="query.data.value" :variant-label="variantLabel" />
    <p v-else-if="query.isError.value" class="tooltip-state text-medium-emphasis">{{ t('tooltip.unavailable') }}</p>
    <div v-else class="tooltip-state" :style="{ '--quality': qualityVar(quality) }">
        <p class="tooltip-state__name">{{ title }}</p>
        <v-progress-linear indeterminate height="2" :aria-label="t('tooltip.loading')" />
    </div>
</template>

<style scoped>
.tooltip-state {
    margin: 0;
    font-size: 0.875rem;
}
.tooltip-state__name {
    margin: 0 0 6px;
    color: rgb(var(--quality));
    font-size: 1rem;
    font-weight: 600;
}
</style>
