import { dateFormat, relativeFormat } from './locale'

const UNITS: readonly [Intl.RelativeTimeFormatUnit, number][] = [
    ['day', 86_400],
    ['hour', 3_600],
    ['minute', 60],
]

/** An RFC 3339 timestamp as a short local date and time. */
export function formatDateTime(iso: string): string {
    return dateFormat({ dateStyle: 'medium', timeStyle: 'short' }).format(new Date(iso))
}

/** How long before `nowMs` the timestamp was, as "5 minutes ago". */
export function formatRelative(iso: string, nowMs: number): string {
    const seconds = Math.round((new Date(iso).getTime() - nowMs) / 1000)
    const relative = relativeFormat({ numeric: 'auto' })
    for (const [unit, size] of UNITS) {
        if (Math.abs(seconds) >= size) return relative.format(Math.trunc(seconds / size), unit)
    }
    return relative.format(seconds, 'second')
}
