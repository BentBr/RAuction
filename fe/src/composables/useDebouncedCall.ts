import { onScopeDispose } from 'vue'

/**
 * Run `action` once the calls stopped for `delayMs`. `flush` runs the pending call at once (on blur
 * or Enter), `cancel` drops it. A call still pending when the scope ends is run, not lost: a field
 * that is removed from the page keeps what the user typed. With `routeKey`, a call is dropped when
 * the key differs from the one at the time it was scheduled: a value typed on one page is never
 * delivered to another (the user went back, or to another item, within the pause).
 */
export function useDebouncedCall<A extends unknown[]>(
    action: (...args: A) => void,
    delayMs = 300,
    routeKey: () => string = () => '',
) {
    let timer: ReturnType<typeof setTimeout> | undefined
    let pending: A | undefined
    let scheduledOn = ''

    function cancel(): void {
        clearTimeout(timer)
        timer = undefined
        pending = undefined
    }
    function flush(): void {
        const args = pending
        cancel()
        if (args !== undefined && scheduledOn === routeKey()) action(...args)
    }
    function schedule(...args: A): void {
        clearTimeout(timer)
        pending = args
        scheduledOn = routeKey()
        timer = setTimeout(flush, delayMs)
    }
    onScopeDispose(flush)
    return { schedule, flush, cancel }
}
