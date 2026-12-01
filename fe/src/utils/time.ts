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

/** The language and time zone dates are written in; both default to the browser's. */
export interface Zone {
    locale?: string
    timeZone?: string
}

/**
 * A moment as the clock reads it in the viewer's time zone: the time alone on the day of `nowMs`,
 * with a short date in front on another day.
 */
export function formatClock(iso: string, nowMs: number, zone: Zone = {}): string {
    const moment = new Date(iso)
    const { locale, timeZone } = zone
    const day = dateFormat({ year: 'numeric', month: 'numeric', day: 'numeric', timeZone }, locale)
    const today = day.format(moment) === day.format(new Date(nowMs))
    const options: Intl.DateTimeFormatOptions = today
        ? { hour: 'numeric', minute: '2-digit', timeZone }
        : { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', timeZone }
    return dateFormat(options, locale).format(moment)
}

/** A moment with the full date and the time zone, for a tooltip. */
export function formatFullDateTime(iso: string, zone: Zone = {}): string {
    return dateFormat({ dateStyle: 'full', timeStyle: 'long', timeZone: zone.timeZone }, zone.locale).format(
        new Date(iso),
    )
}

/** A length of time in whole minutes, split into hours and the minutes left over (rounded to the nearest minute). */
export function hoursAndMinutes(ms: number): { hours: number; minutes: number } {
    const total = Math.max(0, Math.round(ms / 60_000))
    return { hours: Math.floor(total / 60), minutes: total % 60 }
}
