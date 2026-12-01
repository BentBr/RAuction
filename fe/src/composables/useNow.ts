import { computed, onScopeDispose, ref } from 'vue'

/** How often the current time is read again: once a minute is fine enough for what reads it (relative hints, the day, the year). */
export const NOW_REFRESH_MS = 60_000

/**
 * The current time in ms, read again every minute so a page left open keeps its relative times, the
 * day and the year current. `override` (a fixed time, used by tests and callers that know it) wins when
 * it returns a number.
 */
export function useNow(override: () => number | undefined = () => undefined) {
    const ticking = ref(Date.now())
    const timer = setInterval(() => {
        ticking.value = Date.now()
    }, NOW_REFRESH_MS)
    onScopeDispose(() => {
        clearInterval(timer)
    })
    return computed(() => override() ?? ticking.value)
}

const DAY_MS = 86_400_000

/**
 * The start of the current UTC day in ms. It changes once a day, so what depends on it does not
 * recompute on the minute ticks of `useNow`; `override` is a fixed time, as for `useNow`.
 */
export function useUtcToday(override: () => number | undefined = () => undefined) {
    const now = useNow(override)
    return computed(() => Math.floor(now.value / DAY_MS) * DAY_MS)
}
