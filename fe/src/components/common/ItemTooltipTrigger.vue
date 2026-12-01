<script setup lang="ts">
import { onBeforeUnmount, ref, useId, watch } from 'vue'

import ItemTooltipPanel from '@/components/common/ItemTooltipPanel.vue'
import { useHoverCard } from '@/composables/useHoverCard'
import type { MaybeVariantLabel } from '@/utils/variants'

/**
 * Shows the tooltip of an item in a card while its slot content (an item name link or an icon) is
 * hovered for a moment or has keyboard focus. It closes on leave, blur and Escape, stays open while
 * the pointer is over the card, never takes a click from the link and does not open on touch
 * devices. The slot receives `describedby`, the id of the card while it is open: bind it as
 * `aria-describedby` on the focusable element. The tooltip is requested only when the card opens.
 */
defineProps<{
    itemId: number
    name: string
    quality: string | null
    variantLabel?: MaybeVariantLabel | undefined
}>()

const cardId = useId()
const root = ref<HTMLElement | null>(null)
const hover = useHoverCard()
const { open, dismiss } = hover

function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') dismiss()
}

// Escape closes the card also while only the pointer is over it.
watch(open, (isOpen) => {
    if (isOpen) document.addEventListener('keydown', onKeydown)
    else document.removeEventListener('keydown', onKeydown)
})
onBeforeUnmount(() => {
    document.removeEventListener('keydown', onKeydown)
})
</script>

<template>
    <span
        ref="root"
        class="tooltip-trigger"
        @pointerenter="hover.onPointerEnter"
        @pointerleave="hover.onPointerLeave"
        @focusin="hover.onFocusIn"
        @focusout="hover.onFocusOut"
    >
        <slot :describedby="open ? cardId : undefined" />
        <v-overlay
            :model-value="open"
            :activator="root ?? undefined"
            :open-on-click="false"
            :scrim="false"
            persistent
            no-click-animation
            location="bottom start"
            location-strategy="connected"
            scroll-strategy="reposition"
            transition="fade-transition"
            content-class="tooltip-overlay"
        >
            <v-card
                :id="cardId"
                role="tooltip"
                class="tooltip-card pa-3"
                variant="elevated"
                elevation="8"
                @pointerenter="hover.onCardEnter"
                @pointerleave="hover.onCardLeave"
            >
                <ItemTooltipPanel :item-id="itemId" :name="name" :quality="quality" :variant-label="variantLabel" />
            </v-card>
        </v-overlay>
    </span>
</template>

<style scoped>
.tooltip-trigger {
    display: inline-flex;
    min-width: 0;
    max-width: 100%;
}
.tooltip-card {
    width: 320px;
    max-width: calc(100vw - 16px);
    background: rgb(var(--v-theme-surface-light));
    border: 1px solid rgba(var(--v-border-color), var(--v-border-opacity));
}
</style>
