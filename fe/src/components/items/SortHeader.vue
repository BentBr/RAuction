<script setup lang="ts">
import { mdiArrowDown, mdiArrowUp } from '@mdi/js'

/** A sortable column header: the title as a button with its sort direction; the hint is also read out, not only shown on hover. */
defineProps<{ title: string; hint?: string | undefined; order?: 'asc' | 'desc' | undefined }>()
const emit = defineEmits<{ toggle: [] }>()
</script>

<template>
    <button
        type="button"
        class="sort-header"
        :aria-sort="order === undefined ? undefined : order === 'asc' ? 'ascending' : 'descending'"
        @click="emit('toggle')"
    >
        <span>{{ title }}</span>
        <span v-if="hint" class="visually-hidden">{{ hint }}</span>
        <v-icon v-if="order" :icon="order === 'asc' ? mdiArrowUp : mdiArrowDown" size="small" />
        <v-tooltip v-if="hint" activator="parent" location="bottom" :text="hint" />
    </button>
</template>

<style scoped>
.sort-header {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font: inherit;
    color: inherit;
    cursor: pointer;
    background: none;
    border: 0;
    padding: 0;
}
</style>
