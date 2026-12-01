<script setup lang="ts">
import ApiErrorAlert from './ApiErrorAlert.vue'

/**
 * The one way a page shows the state of a query: an error with a retry, a loading indicator while
 * there is no data yet, a thin progress bar while refetching over data that is still valid, the
 * empty text, or the content. The empty text never shows together with an error.
 */
defineProps<{
    error?: unknown
    /** No data yet (first load, or the selection changed). */
    pending?: boolean
    /** A request is running, also over data that stays visible (paging). */
    fetching?: boolean
    /** The request worked and returned nothing to list. */
    empty?: boolean
    emptyText: string
}>()
const emit = defineEmits<{ retry: [] }>()
</script>

<template>
    <ApiErrorAlert v-if="error !== undefined && error !== null" :error="error" @retry="emit('retry')" />
    <template v-else>
        <v-progress-linear v-if="pending || fetching" indeterminate height="2" color="primary" />
        <template v-if="!pending">
            <p v-if="empty" class="text-body-2 text-medium-emphasis py-4">{{ emptyText }}</p>
            <slot v-else />
        </template>
    </template>
</template>
