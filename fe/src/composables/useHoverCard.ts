import { onScopeDispose, ref } from 'vue'

const OPEN_DELAY_MS = 250
/** Long enough to cross the gap between a trigger and its card. */
const CLOSE_DELAY_MS = 120

/** Whether the device has a pointer that can hover; without the media query support it is assumed. */
function canHover(): boolean {
    return typeof window.matchMedia !== 'function' || window.matchMedia('(hover: hover)').matches
}

/** Whether focus came by keyboard (a click focuses too, and must not open the card). */
function isKeyboardFocus(event: FocusEvent): boolean {
    try {
        return event.target instanceof Element ? event.target.matches(':focus-visible') : true
    } catch {
        return true
    }
}

/**
 * When a hover card is open: 250 ms after the pointer enters its trigger, at once on keyboard focus,
 * and a moment after the pointer and focus have left both trigger and card, so the pointer can move
 * onto the card. `dismiss` (Escape) closes it until the pointer and focus have left. Nothing opens
 * on a device that cannot hover or for a touch pointer.
 */
export function useHoverCard() {
    const open = ref(false)
    let pointer = false
    let card = false
    let focused = false
    let dismissed = false
    let timer: ReturnType<typeof setTimeout> | undefined

    function clear(): void {
        if (timer !== undefined) clearTimeout(timer)
        timer = undefined
    }

    function sync(immediate: boolean): void {
        clear()
        const any = pointer || card || focused
        if (!any) dismissed = false
        const wanted = any && !dismissed
        if (wanted === open.value) return
        if (immediate && wanted) {
            open.value = true
            return
        }
        timer = setTimeout(
            () => {
                open.value = wanted
            },
            wanted ? OPEN_DELAY_MS : CLOSE_DELAY_MS,
        )
    }

    function dismiss(): void {
        clear()
        dismissed = true
        open.value = false
    }

    onScopeDispose(clear)

    return {
        open,
        dismiss,
        onPointerEnter(event: PointerEvent): void {
            if (event.pointerType === 'touch' || !canHover()) return
            pointer = true
            sync(false)
        },
        onPointerLeave(): void {
            pointer = false
            sync(false)
        },
        onCardEnter(): void {
            card = true
            sync(false)
        },
        onCardLeave(): void {
            card = false
            sync(false)
        },
        onFocusIn(event: FocusEvent): void {
            if (!canHover() || !isKeyboardFocus(event)) return
            focused = true
            sync(true)
        },
        onFocusOut(): void {
            focused = false
            sync(false)
        },
    }
}
