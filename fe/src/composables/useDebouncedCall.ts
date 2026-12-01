import { onScopeDispose } from 'vue'

/** Run `action` once the calls stopped for `delayMs`; a pending run is dropped with its scope. */
export function useDebouncedCall<A extends unknown[]>(action: (...args: A) => void, delayMs = 300) {
    let timer: ReturnType<typeof setTimeout> | undefined

    function cancel(): void {
        clearTimeout(timer)
        timer = undefined
    }
    function schedule(...args: A): void {
        cancel()
        timer = setTimeout(() => {
            timer = undefined
            action(...args)
        }, delayMs)
    }
    onScopeDispose(cancel)
    return { schedule, cancel }
}
