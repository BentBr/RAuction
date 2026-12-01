import { computed, ref, type WritableComputedRef, watch } from 'vue'

import { useDebouncedCall } from './useDebouncedCall'

/**
 * A text field that reports its value after the user stopped typing for `delayMs`. It follows
 * `source` (the value the URL holds), so a reset or a link replaces what is typed; typing and the
 * echo of the committed value do not fight. A cleared field (`null`, as `v-text-field clearable`
 * sets it) reads as an empty text.
 */
export function useDebouncedText(
    source: () => string,
    commit: (value: string) => void,
    normalize: (value: string) => string,
    delayMs = 300,
): WritableComputedRef<string, string | null | undefined> {
    const text = ref(source())
    const { schedule } = useDebouncedCall((typed: string) => {
        const value = normalize(typed)
        if (value !== source()) commit(value)
    }, delayMs)

    watch(source, (next) => {
        if (normalize(text.value) !== next) text.value = next
    })
    watch(text, (next) => {
        schedule(next)
    })
    return computed({
        get: () => text.value,
        set: (next: string | null | undefined) => {
            text.value = next ?? ''
        },
    })
}
