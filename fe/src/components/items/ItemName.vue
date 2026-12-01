<script setup lang="ts">
import ItemIcon from '@/components/common/ItemIcon.vue'
import { qualityVar } from '@/utils/quality'

/**
 * An item's icon and name in its quality colour, linking to the item page. A `variant` other than
 * the plain item (empty) opens that variant and shows as a small caption.
 */
defineProps<{ itemId: number; name: string; quality: string | null; iconUrl: string | null; variant?: string }>()
</script>

<template>
    <router-link
        :to="{ name: 'item', params: { itemId }, query: variant ? { variant } : {} }"
        class="item-name"
        :style="{ '--quality': qualityVar(quality) }"
    >
        <ItemIcon :url="iconUrl" :quality="quality" />
        <span class="item-name__label">
            <span class="item-name__text">{{ name }}</span>
            <span v-if="variant" class="item-name__variant text-caption text-medium-emphasis">{{ variant }}</span>
        </span>
    </router-link>
</template>

<style scoped>
.item-name {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    text-decoration: none;
}
.item-name__label {
    display: flex;
    flex-direction: column;
    min-width: 0;
}
.item-name__variant {
    overflow-wrap: anywhere;
}
.item-name__text {
    color: rgb(var(--quality));
    font-weight: 500;
    overflow-wrap: anywhere;
}
.item-name:hover .item-name__text,
.item-name:focus-visible .item-name__label {
    display: flex;
    flex-direction: column;
    min-width: 0;
}
.item-name__variant {
    overflow-wrap: anywhere;
}
.item-name__text {
    text-decoration: underline;
}
</style>
