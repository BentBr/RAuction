<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { isRetryable } from '@/api/errors'

import ApiErrorAlert from './ApiErrorAlert.vue'

/**
 * The one way a page shows the state of a query: an error with a retry, a loading indicator while
 * there is no data yet, a thin progress bar while refetching over data that is still valid, the
 * empty text, or the content. The empty text never shows together with an error. When a refetch
 * fails while data is still there (`hasData`), the data stays and a compact warning with a retry
 * shows above it instead of the full error.
 */
const props = defineProps<{
    error?: unknown
    /** No data yet (first load, or the selection changed). */
    pending?: boolean
    /** A request is running, also over data that stays visible (paging). */
    fetching?: boolean
    /** The request worked and returned nothing to list. */
    empty?: boolean
    emptyText?: string
    /** There is data to show, so a failed refetch must not replace it. */
    hasData?: boolean
}>()
const emit = defineEmits<{ retry: [] }>()
const { t } = useI18n()
const failed = computed(() => props.error !== undefined && props.error !== null)
</script>

<template>
    <ApiErrorAlert v-if="failed && !hasData" :error="error" @retry="emit('retry')" />
    <template v-else>
        <v-alert v-if="failed" type="warning" density="compact" class="mb-2" :text="t('errors.stale')">
            <template #append>
                <v-btn v-if="isRetryable(error)" @click="emit('retry')">{{ t('errors.retry') }}</v-btn>
            </template>
        </v-alert>
        <v-progress-linear v-if="pending || fetching" indeterminate height="2" color="primary" />
        <template v-if="!pending">
            <template v-if="empty">
                <p v-if="emptyText" class="text-body-2 text-medium-emphasis py-4">{{ emptyText }}</p>
            </template>
            <slot v-else />
        </template>
    </template>
</template>
