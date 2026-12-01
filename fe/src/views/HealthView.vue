<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { useHealth } from '@/api/hooks/health'
import QueryState from '@/components/common/QueryState.vue'
import { formatAge, formatMicrosAsMs, formatWholeMs, NO_VALUE } from '@/utils/duration'

const { t } = useI18n()
const { data, error, isPending, isFetching, refetch } = useHealth()
const showRaw = ref(false)

const MAX_ID_LENGTH = 13

interface HealthChip {
    key: string
    label: string
    value: string
    color?: string
    /** Text that explains the chip; shown for assistive technology too, not only on hover. */
    hint?: string
    mono?: boolean
    title?: string
}

/** A text field of the response; a missing one (not a string at runtime) shows as a dash. */
function textOrDash(value: unknown): string {
    return typeof value === 'string' && value !== '' ? value : NO_VALUE
}

const overall = computed(() => {
    if (error.value) return { color: 'error', text: t('health.status.unreachable') }
    // Typed as text: a newer API may send a status this page does not know yet.
    const status: string | undefined = data.value?.health.status
    if (status === undefined) return null
    if (status === 'ok') return { color: 'success', text: t('health.status.ok') }
    if (status === 'degraded') return { color: 'warning', text: t('health.status.degraded') }
    // A status this page does not know is shown neutrally, never as a raw message key.
    return { color: 'secondary', text: t('health.status.unknown') }
})

/** An age that is missing (`null`, or absent from the response) reads as "none yet". */
function ageSentence(seconds: number | null | undefined, known: string, none: string): string {
    return typeof seconds === 'number' ? t(known, { age: formatAge(seconds) }) : t(none)
}

const chips = computed<HealthChip[]>(() => {
    const reading = data.value
    if (reading === undefined) return []
    const { health } = reading
    const requestId = textOrDash(health.request_id)
    return [
        health.db_ok
            ? { key: 'database', label: t('health.database'), value: formatMicrosAsMs(health.db_latency_us) }
            : { key: 'database', label: t('health.database'), value: t('health.databaseDown'), color: 'error' },
        {
            key: 'scanner',
            label: t('health.scanner'),
            value: t(health.scanner_ok ? 'health.scannerAlive' : 'health.scannerStalled'),
            color: health.scanner_ok ? 'success' : 'warning',
            hint: `${ageSentence(health.last_check_age_seconds, 'health.lastCheck', 'health.noCheck')} ${ageSentence(health.last_scan_age_seconds, 'health.lastScan', 'health.noScan')}`,
        },
        { key: 'server', label: t('health.server'), value: formatMicrosAsMs(health.server_duration_us) },
        { key: 'network', label: t('health.network'), value: formatWholeMs(reading.networkMs) },
        { key: 'version', label: t('health.version'), value: textOrDash(health.version) },
        {
            key: 'request',
            label: t('health.requestId'),
            value: requestId.length > MAX_ID_LENGTH ? `${requestId.slice(0, MAX_ID_LENGTH)}…` : requestId,
            title: requestId,
            mono: true,
        },
    ]
})

const raw = computed(() => (data.value === undefined ? '' : JSON.stringify(data.value.body, null, 2)))
</script>

<template>
    <v-card border flat>
        <v-card-title class="d-flex align-center flex-wrap ga-2">
            <h1 class="health-title">{{ t('health.title') }}</h1>
            <span class="health-status" aria-live="polite">
                <v-chip v-if="overall" :color="overall.color">{{ overall.text }}</v-chip>
            </span>
        </v-card-title>
        <v-card-subtitle class="text-wrap">{{ t('health.subtitle') }}</v-card-subtitle>
        <v-card-text>
            <QueryState
                :error="error"
                :pending="isPending"
                :fetching="isFetching"
                :has-data="data !== undefined"
                @retry="refetch()"
            >
                <ul class="health-chips">
                    <li v-for="chip in chips" :key="chip.key" :data-chip="chip.key">
                        <v-chip
                            :color="chip.color"
                            :title="chip.title ?? chip.hint"
                            :aria-describedby="chip.hint ? `health-hint-${chip.key}` : undefined"
                            :class="{ 'font-mono': chip.mono }"
                        >
                            <span class="text-medium-emphasis mr-1">{{ chip.label }}</span>
                            <span class="tabular">{{ chip.value }}</span>
                        </v-chip>
                        <span v-if="chip.hint" :id="`health-hint-${chip.key}`" class="visually-hidden">
                            {{ chip.hint }}
                        </span>
                    </li>
                </ul>
                <div class="d-flex ga-2 mt-4">
                    <v-btn
                        variant="outlined"
                        :aria-expanded="showRaw"
                        aria-controls="health-raw"
                        @click="showRaw = !showRaw"
                    >
                        {{ t(showRaw ? 'health.hideRaw' : 'health.showRaw') }}
                    </v-btn>
                    <v-btn variant="outlined" :loading="isFetching" @click="refetch()">{{ t('health.refresh') }}</v-btn>
                </div>
                <div v-if="showRaw" id="health-raw" class="mt-3">
                    <p id="health-raw-caption" class="text-caption text-medium-emphasis">
                        {{ t('health.rawCaption') }}
                    </p>
                    <pre class="health-raw" aria-labelledby="health-raw-caption">{{ raw }}</pre>
                </div>
            </QueryState>
        </v-card-text>
    </v-card>
</template>

<style scoped>
.health-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 0;
    list-style: none;
}
.health-title {
    font-size: 1.25rem;
    font-weight: 600;
    line-height: 1.75rem;
}
.font-mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.health-raw {
    max-width: 100%;
    overflow-x: auto;
    padding: 12px;
    border-radius: 4px;
    background: rgb(var(--v-theme-surface-light));
    font-size: 0.8125rem;
}
</style>
