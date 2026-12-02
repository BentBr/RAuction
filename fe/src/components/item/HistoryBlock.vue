<script setup lang="ts">
import type { Faction } from '@/api/types'
import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import FactionChip from '@/components/common/FactionChip.vue'
import type { FactionFailure } from '@/composables/useItemHistory'

/**
 * The frame of one chart of the item history, with the state of its own requests: a progress bar
 * while one is under way, the factions that failed with a text saying which chart misses them and
 * a retry each, and then the chart (the slot), dimmed while it is being replaced, or the empty
 * text. The empty text shows only when nothing is loading and nothing failed.
 */
defineProps<{
    fetching: boolean
    failures: FactionFailure[]
    /** Which chart the failed factions are missing from. */
    failedText: string
    /** Whether there is anything to draw. */
    hasData: boolean
    emptyText: string
}>()
const emit = defineEmits<{ retry: [faction: Faction] }>()
</script>

<template>
    <div class="history-block">
        <v-progress-linear v-if="fetching" indeterminate height="2" color="primary" />
        <div v-for="failure in failures" :key="failure.faction" class="history-block__failure mb-2">
            <FactionChip :faction="failure.faction" />
            <span class="text-body-2 ms-2">{{ failedText }}</span>
            <ApiErrorAlert :error="failure.error" @retry="emit('retry', failure.faction)" />
        </div>
        <div v-if="hasData" class="history-charts" :class="{ 'history-charts--busy': fetching }" :aria-busy="fetching">
            <slot />
        </div>
        <p v-else-if="!fetching && failures.length === 0" class="text-body-2 text-medium-emphasis py-4">
            {{ emptyText }}
        </p>
    </div>
</template>

<style scoped>
.history-charts {
    transition: opacity 0.15s;
}
/* The previous points stay visible, dimmed, until the new ones arrive. */
.history-charts--busy {
    opacity: 0.5;
}
</style>
