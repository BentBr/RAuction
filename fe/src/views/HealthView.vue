<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { useHealth } from '@/api/hooks/health'
import QueryState from '@/components/common/QueryState.vue'
import { formatAge, formatMicrosAsMs } from '@/utils/duration'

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

const overall = computed(() => {
    if (error.value) return { color: 'error', text: t('health.status.unreachable') }
    const status = data.value?.health.status
    if (status === undefined) return null
    return { color: status === 'ok' ? 'success' : 'warning', text: t(`health.status.${status}`) }
})

function age(seconds: number | null): string {
    return seconds === null ? t('health.noData') : formatAge(seconds)
}

const chips = computed<HealthChip[]>(() => {
    const reading = data.value
    if (reading === undefined) return []
    const { health } = reading
    const requestId = health.request_id
    return [
        health.db_ok
            ? { key: 'database', label: t('health.database'), value: formatMicrosAsMs(health.db_latency_us) }
            : { key: 'database', label: t('health.database'), value: t('health.databaseDown'), color: 'error' },
        {
            key: 'scanner',
            label: t('health.scanner'),
            value: t(health.scanner_ok ? 'health.scannerAlive' : 'health.scannerStalled'),
            color: health.scanner_ok ? 'success' : 'warning',
            hint: t('health.scannerAges', {
                check: age(health.last_check_age_seconds),
                scan: age(health.last_scan_age_seconds),
            }),
        },
        { key: 'server', label: t('health.server'), value: formatMicrosAsMs(health.server_duration_us) },
        { key: 'network', label: t('health.network'), value: `${String(Math.round(reading.networkMs))} ms` },
        { key: 'version', label: t('health.version'), value: health.version },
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
            <v-chip v-if="overall" :color="overall.color" class="health-status">{{ overall.text }}</v-chip>
        </v-card-title>
        <v-card-subtitle class="text-wrap">{{ t('health.subtitle') }}</v-card-subtitle>
        <v-card-text>
            <QueryState
                :error="error"
                :pending="isPending"
                :fetching="isFetching"
                :has-data="data !== undefined"
                :empty-text="t('health.title')"
                @retry="refetch()"
            >
                <ul class="health-chips">
                    <li v-for="chip in chips" :key="chip.key" :data-chip="chip.key">
                        <v-chip :color="chip.color" :title="chip.title" :class="{ 'font-mono': chip.mono }">
                            <span class="text-medium-emphasis mr-1">{{ chip.label }}</span>
                            <span class="tabular">{{ chip.value }}</span>
                            <v-tooltip v-if="chip.hint" activator="parent" location="bottom" :text="chip.hint" />
                        </v-chip>
                        <span v-if="chip.hint" class="visually-hidden">{{ chip.hint }}</span>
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
                <pre v-if="showRaw" id="health-raw" class="health-raw mt-3">{{ raw }}</pre>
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
