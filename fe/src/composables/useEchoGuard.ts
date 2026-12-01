import { onScopeDispose } from 'vue'

/** How long after a report the source may still echo it; later, an equal value is an outside change. */
export const ECHO_WINDOW_MS = 2000

/**
 * Tells the echo of a field's own report from an outside change of the value it follows. `expect`
 * notes a reported value; `isEcho` (called with each new source value) answers whether it is that
 * echo and forgets the note either way. A report the source never echoes (rejected, or normalised
 * away) is forgotten after `ECHO_WINDOW_MS`, so a later outside change to the same value is not
 * mistaken for an echo.
 */
export function useEchoGuard<T>() {
    let expected: { value: T } | null = null
    let expire: ReturnType<typeof setTimeout> | undefined

    function forget(): void {
        clearTimeout(expire)
        expected = null
    }
    function expectEcho(value: T): void {
        clearTimeout(expire)
        expected = { value }
        expire = setTimeout(forget, ECHO_WINDOW_MS)
    }
    function isEcho(next: T): boolean {
        const echo = expected !== null && expected.value === next
        forget()
        return echo
    }
    onScopeDispose(forget)
    return { expectEcho, isEcho }
}
