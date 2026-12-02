<script setup lang="ts">
/**
 * Two related fields under one name (a level range, a price range): a labelled group of equal columns.
 * With `labelHidden` the name is for assistive technology only, so the fields start at the group's top
 * edge and line up with the fields beside the group; their own labels then say what the group is.
 */
defineProps<{ label: string; labelHidden?: boolean }>()
</script>

<template>
    <fieldset class="filter-group">
        <legend
            class="filter-group__label"
            :class="labelHidden ? 'visually-hidden' : 'text-caption text-medium-emphasis'"
        >
            {{ label }}
        </legend>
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
    gap: var(--filter-group-gap, 8px);
    align-items: start;
}
</style>
