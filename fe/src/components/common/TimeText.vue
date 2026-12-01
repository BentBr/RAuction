<script setup lang="ts">
import { computed } from 'vue'

import { formatDateTime, formatRelative } from '@/utils/time'

const props = defineProps<{ iso: string | null | undefined }>()

const absolute = computed(() => (props.iso ? formatDateTime(props.iso) : null))
const relative = computed(() => (props.iso ? formatRelative(props.iso, Date.now()) : null))
</script>

<template>
    <time v-if="iso" class="tabular nowrap" :datetime="iso" :title="relative ?? undefined">{{ absolute }}</time>
    <span v-else class="text-medium-emphasis">—</span>
</template>
