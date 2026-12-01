<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useNow } from '@/composables/useNow'
import { useSelectedRuleset } from '@/composables/useSelectedRuleset'
import { formatClock, formatFullDateTime, hoursAndMinutes, type Zone } from '@/utils/time'

/** An update that is late by no more than this is still expected, not overdue. */
const OVERDUE_AFTER_MS = 5 * 60_000

/**
 * When the selected ruleset was last scanned and when its next update is expected, in the viewer's
 * time zone, with a relative hint that follows the clock. Nothing while the rulesets load or failed
 * (the page gate says so).
 */
const props = defineProps<{
    /** The current time in ms; the minute clock when not given. */
    now?: number
    /** Language and time zone of the times; the browser's when not given. */
    zone?: Zone
}>()
const { t } = useI18n()
const { ruleset } = useSelectedRuleset()
const now = useNow(() => props.now)
const zone = computed(() => props.zone ?? {})

/** "in 12 min", "in 1 h 5 min", "in 2 h". */
function relativeText(ms: number): string {
    const { hours, minutes } = hoursAndMinutes(ms)
    const span =
        hours === 0
            ? t('status.span.minutes', { minutes })
            : minutes === 0
              ? t('status.span.hours', { hours })
              : t('status.span.hoursMinutes', { hours, minutes })
    return t('status.in', { span })
}

interface Segment {
    key: string
    text: string
    title: string
    overdue: boolean
}

/** The last scan, then the next expected update (or the overdue one), as the line reads. */
const segments = computed<Segment[]>(() => {
    const scanned = ruleset.value?.last_scan_at ?? null
    if (scanned === null) return []
    const list: Segment[] = [
        {
            key: 'last',
            text: t('status.lastScan', { time: formatClock(scanned, now.value, zone.value) }),
            title: formatFullDateTime(scanned, zone.value),
            overdue: false,
        },
    ]
    const due = ruleset.value?.next_expected_at ?? null
    if (due !== null) {
        const time = formatClock(due, now.value, zone.value)
        const remaining = new Date(due).getTime() - now.value
        const overdue = -remaining > OVERDUE_AFTER_MS
        const text = overdue
            ? t('status.overdue', { time })
            : remaining >= 30_000
              ? t('status.expected', { time, relative: relativeText(remaining) })
              : t('status.soon')
        list.push({ key: 'next', text, title: formatFullDateTime(due, zone.value), overdue })
    }
    return list
})
</script>

<template>
    <p v-if="ruleset" class="ruleset-status text-caption text-medium-emphasis">
        <template v-for="(segment, index) in segments" :key="segment.key">
            <template v-if="index > 0">{{ t('common.separator') }}</template><span
                :class="[`ruleset-status__${segment.key}`, { 'ruleset-status__overdue': segment.overdue }]"
                :title="segment.title"
                >{{ segment.text }}</span
            >
        </template>
        <template v-if="segments.length === 0">{{ t('status.noScan') }}</template>
    </p>
</template>

<style scoped>
.ruleset-status {
    margin: 0;
}
.ruleset-status__overdue {
    color: rgb(var(--v-theme-warning));
}
</style>
