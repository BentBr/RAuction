import { computed, ref, type WritableComputedRef, watch } from 'vue'

import { useDebouncedCall } from './useDebouncedCall'

/**
 * A text field that reports its value after the user stopped typing for `delayMs`, at once on
 * `flush` (blur, Enter) and when the field goes away. A value equal to the current one is not
 * reported. It follows `source` (the value the URL holds): a reset, a link or the back button
 * replaces what is typed and drops a pending report, while the echo of its own report changes
 * nothing. A value typed on another page than the one it is due on is dropped (`routeKey`). A cleared field (`null`, as `v-text-field clearable` sets it) reads as an empty text.
 */
export function useDebouncedText(
    source: () => string,
    commit: (value: string) => void,
    normalize: (value: string) => string,
    delayMs = 300,
    routeKey: () => string = () => '',
): { text: WritableComputedRef<string, string | null | undefined>; flush: () => void } {
    const text = ref(source())
    let reported: string | null = null
    const { schedule, flush, cancel } = useDebouncedCall(
        (typed: string) => {
            const value = normalize(typed)
            if (value === source()) return
            reported = value
            commit(value)
        },
        delayMs,
        routeKey,
    )

    watch(source, (next) => {
        if (next === reported) {
            reported = null
            return
        }
        reported = null
        if (normalize(text.value) === next) return
        cancel()
        text.value = next
    })
    watch(text, (next) => {
        schedule(next)
    })
    return {
        text: computed({
            get: () => text.value,
            set: (next: string | null | undefined) => {
                text.value = next ?? ''
            },
        }),
        flush,
    }
}
