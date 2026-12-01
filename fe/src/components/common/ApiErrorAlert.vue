<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import { errorMessageKey, isRetryable } from '@/api/errors'

defineProps<{ error: unknown }>()
const emit = defineEmits<{ retry: [] }>()
const { t } = useI18n()
</script>

<template>
    <v-alert type="error" :text="t(errorMessageKey(error))">
        <template #append>
            <v-btn v-if="isRetryable(error)" @click="emit('retry')">{{ t('errors.retry') }}</v-btn>
        </template>
    </v-alert>
</template>
