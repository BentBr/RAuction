<script setup lang="ts">
/** Two related fields under one name (a level range, a price range): a labelled group of equal columns. */
defineProps<{ label: string }>()
</script>

<template>
    <fieldset class="filter-group">
        <legend class="filter-group__label text-caption text-medium-emphasis">{{ label }}</legend>
        <div class="filter-group__fields"><slot /></div>
    </fieldset>
</template>

<style scoped>
.filter-group {
    border: 0;
    margin: 0;
    padding: 0;
    min-width: 0;
}
.filter-group__label {
    padding: 0;
    margin-bottom: 4px;
}
.filter-group__fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    align-items: start;
}
</style>
