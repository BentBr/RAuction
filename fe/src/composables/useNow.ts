import { computed, onScopeDispose, ref } from 'vue'

/** How often the current time is read again; coarse, because only the UTC day matters to its users. */
export const NOW_REFRESH_MS = 60_000

/**
 * The current time in ms, read again every minute so a page left open across a day change updates
 * what depends on it. `override` (a fixed time, used by tests and callers that know it) wins when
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
