import { onScopeDispose } from 'vue'

/**
 * Run `action` once the calls stopped for `delayMs`. `flush` runs the pending call at once (on blur
 * or Enter), `cancel` drops it. A call still pending when the scope ends is run, not lost: a field
 * that is removed from the page keeps what the user typed.
 */
export function useDebouncedCall<A extends unknown[]>(action: (...args: A) => void, delayMs = 300) {
    let timer: ReturnType<typeof setTimeout> | undefined
    let pending: A | undefined

    function cancel(): void {
        clearTimeout(timer)
        timer = undefined
        pending = undefined
    }
    function flush(): void {
        const args = pending
        cancel()
        if (args !== undefined) action(...args)
    }
    function schedule(...args: A): void {
        clearTimeout(timer)
        pending = args
        timer = setTimeout(flush, delayMs)
    }
    onScopeDispose(flush)
    return { schedule, flush, cancel }
}
