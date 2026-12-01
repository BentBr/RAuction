<script setup lang="ts">
import ItemIcon from '@/components/common/ItemIcon.vue'
import { qualityVar } from '@/utils/quality'

/** The item's large icon and its name in the quality colour. */
defineProps<{ name: string; quality: string | null; iconUrl: string | null }>()
</script>

<template>
    <div class="item-header d-flex align-center ga-3 mb-4" :style="{ '--quality': qualityVar(quality) }">
        <ItemIcon :url="iconUrl" :quality="quality" :size="64" />
        <h1 class="item-header__name text-h5">{{ name }}</h1>
    </div>
</template>

<style scoped>
.item-header__name {
    color: rgb(var(--quality));
    overflow-wrap: anywhere;
}
</style>
