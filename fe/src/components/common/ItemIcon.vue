<script setup lang="ts">
import { mdiHelp } from '@mdi/js'
import { computed } from 'vue'

import { qualityVar } from '@/utils/quality'

const props = defineProps<{ url: string | null; quality: string | null }>()

const style = computed(() => ({ '--quality': qualityVar(props.quality) }))
const hasIcon = computed(() => props.url !== null && props.url !== '')
</script>

<template>
    <span class="item-icon" :style="style">
        <img v-if="hasIcon" class="item-icon__image" :src="url ?? undefined" alt="" loading="lazy" />
        <v-icon v-else class="item-icon__placeholder" :icon="mdiHelp" size="20" />
    </span>
</template>

<style scoped>
.item-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 36px;
    height: 36px;
    box-sizing: border-box;
    border: 2px solid rgb(var(--quality));
    border-radius: 4px;
    overflow: hidden;
    background: rgb(var(--v-theme-surface-variant));
}
.item-icon__image {
    width: 100%;
    height: 100%;
    object-fit: cover;
}
.item-icon__placeholder {
    opacity: 0.5;
}
</style>
