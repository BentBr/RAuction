import { formatCount } from './number'

const MINUTE = 60
const HOUR = 3_600
const DAY = 86_400

/** Microseconds as milliseconds with one decimal ("1.5 ms"), rounded with integer arithmetic. */
export function formatMicrosAsMs(us: number): string {
    const tenths = Math.round(Math.max(0, us) / 100)
    return `${formatCount(Math.floor(tenths / 10))}.${String(tenths % 10)} ms`
}

/** An age in seconds as its largest whole unit: "42 s", "5 min", "3 h", "2 d". */
export function formatAge(seconds: number): string {
    const value = Math.max(0, Math.floor(seconds))
    if (value < MINUTE) return `${String(value)} s`
    if (value < HOUR) return `${String(Math.floor(value / MINUTE))} min`
    if (value < DAY) return `${String(Math.floor(value / HOUR))} h`
    return `${String(Math.floor(value / DAY))} d`
}
