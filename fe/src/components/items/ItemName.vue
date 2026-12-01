<script setup lang="ts">
import ItemIcon from '@/components/common/ItemIcon.vue'
import { qualityVar } from '@/utils/quality'

/** An item's icon and name in its quality colour, linking to the item page. */
defineProps<{ itemId: number; name: string; quality: string | null; iconUrl: string | null }>()
</script>

<template>
    <router-link
        :to="{ name: 'item', params: { itemId } }"
        class="item-name"
        :style="{ '--quality': qualityVar(quality) }"
    >
        <ItemIcon :url="iconUrl" :quality="quality" />
        <span class="item-name__text">{{ name }}</span>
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
.item-name__text {
    color: rgb(var(--quality));
    font-weight: 500;
    overflow-wrap: anywhere;
}
.item-name:hover .item-name__text,
.item-name:focus-visible .item-name__text {
    text-decoration: underline;
}
</style>
