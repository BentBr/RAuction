<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useItemTooltip } from '@/api/hooks/itemTooltip'
import ItemTooltip from '@/components/common/ItemTooltip.vue'
import { tooltipQualityVar } from '@/utils/quality'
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
    <div class="tooltip-frame">
        <ItemTooltip v-if="query.data.value" :item="query.data.value" :variant-label="variantLabel" />
        <p v-else-if="query.isError.value" class="tooltip-state tooltip-state--muted">{{ t('tooltip.unavailable') }}</p>
        <div v-else class="tooltip-state" :style="{ '--quality': tooltipQualityVar(quality) }">
            <p class="tooltip-state__name">{{ title }}</p>
            <v-progress-linear indeterminate height="2" color="primary" :aria-label="t('tooltip.loading')" />
        </div>
    </div>
</template>

<style scoped>
/* The look of the game's tooltip: dark in both app themes, a light border and a dark inner outline. */
.tooltip-frame {
    box-sizing: border-box;
    width: 100%;
    padding: 8px 10px;
    border: 1px solid rgba(var(--v-theme-tooltip-border), 0.7);
    border-radius: 6px;
    background: rgba(var(--v-theme-tooltip-surface), 0.94);
    box-shadow: inset 0 0 0 1px rgb(var(--v-theme-tooltip-surface));
    color: rgb(var(--v-theme-tooltip-text));
    /* A popup sets its limit; the inline panel has none. */
    max-height: var(--tooltip-max-height, none);
    overflow-y: auto;
}
.tooltip-state {
    margin: 0;
    font-size: 0.84rem;
}
.tooltip-state--muted {
    color: rgb(var(--v-theme-tooltip-muted));
}
.tooltip-state__name {
    margin: 0 0 6px;
    color: rgb(var(--quality));
    font-size: 1rem;
    font-weight: 600;
}
</style>
