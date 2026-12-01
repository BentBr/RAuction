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

/**
 * A moment as the clock reads it in the viewer's time zone: the time alone on the day of `nowMs`,
 * with a short date in front on another day.
 */
export function formatClock(iso: string, nowMs: number): string {
    const moment = new Date(iso)
    const today = moment.toDateString() === new Date(nowMs).toDateString()
    const options: Intl.DateTimeFormatOptions = today
        ? { hour: 'numeric', minute: '2-digit' }
        : { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }
    return dateFormat(options).format(moment)
}

/** A moment with the full date and the time zone, for a tooltip. */
export function formatFullDateTime(iso: string): string {
    return dateFormat({ dateStyle: 'full', timeStyle: 'long' }).format(new Date(iso))
}
