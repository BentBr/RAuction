import { onScopeDispose, ref, type Ref, watch } from 'vue'

/**
 * A text field that reports its value after the user stopped typing for `delayMs`. It follows
 * `source` (the value the URL holds), so a reset or a link replaces what is typed; typing and the
 * echo of the committed value do not fight.
 */
export function useDebouncedText(
    source: () => string,
    commit: (value: string) => void,
    normalize: (value: string) => string,
    delayMs = 300,
): Ref<string> {
    const text = ref(source())
    let timer: ReturnType<typeof setTimeout> | undefined

    watch(source, (next) => {
        if (normalize(text.value) !== next) text.value = next
    })
    watch(text, (next) => {
        clearTimeout(timer)
        timer = setTimeout(() => {
            const value = normalize(next)
            if (value !== source()) commit(value)
        }, delayMs)
    })
    onScopeDispose(() => {
        clearTimeout(timer)
    })
    return text
}
