import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'

import { useHoverCard } from '@/composables/useHoverCard'

import { stubHover } from '../helpers/hover'

function mouse(type = 'mouse'): PointerEvent {
    return Object.assign(new Event('pointerenter'), { pointerType: type }) as PointerEvent
}

function focus(visible: boolean | 'throws'): FocusEvent {
    const target = document.createElement('a')
    vi.spyOn(target, 'matches').mockImplementation(() => {
        if (visible === 'throws') throw new SyntaxError('unsupported selector')
        return visible
    })
    return { target } as unknown as FocusEvent
}

const scope = effectScope()
/** The composable inside an effect scope, as a component runs it. */
const useCard = () => scope.run(() => useHoverCard()) ?? useHoverCard()

describe('useHoverCard', () => {
    beforeEach(() => {
        vi.useFakeTimers()
        stubHover(true)
    })
    afterEach(() => {
        vi.useRealTimers()
        vi.unstubAllGlobals()
    })

    it('opens 250 ms after the pointer enters and closes shortly after it leaves', () => {
        const card = useCard()
        card.onPointerEnter(mouse())
        vi.advanceTimersByTime(249)
        expect(card.open.value).toBe(false)
        vi.advanceTimersByTime(1)
        expect(card.open.value).toBe(true)
        card.onPointerLeave()
        expect(card.open.value).toBe(true)
        vi.advanceTimersByTime(200)
        expect(card.open.value).toBe(false)
    })

    it('does not open when the pointer leaves before the delay', () => {
        const card = useCard()
        card.onPointerEnter(mouse())
        vi.advanceTimersByTime(100)
        card.onPointerLeave()
        vi.advanceTimersByTime(1000)
        expect(card.open.value).toBe(false)
    })

    it('stays open while the pointer is over the card', () => {
        const card = useCard()
        card.onPointerEnter(mouse())
        vi.advanceTimersByTime(250)
        card.onPointerLeave()
        card.onCardEnter()
        vi.advanceTimersByTime(1000)
        expect(card.open.value).toBe(true)
        card.onCardLeave()
        vi.advanceTimersByTime(200)
        expect(card.open.value).toBe(false)
    })

    it('opens at once on keyboard focus and closes on blur', () => {
        const card = useCard()
        card.onFocusIn(focus(true))
        expect(card.open.value).toBe(true)
        card.onFocusOut()
        vi.advanceTimersByTime(200)
        expect(card.open.value).toBe(false)
    })

    it('ignores the focus a mouse click gives, and opens when the browser cannot tell', () => {
        const card = useCard()
        card.onFocusIn(focus(false))
        expect(card.open.value).toBe(false)
        card.onFocusIn(focus('throws'))
        expect(card.open.value).toBe(true)
    })

    it('closes on dismiss and stays closed until the pointer and focus have left', () => {
        const card = useCard()
        card.onFocusIn(focus(true))
        card.dismiss()
        expect(card.open.value).toBe(false)
        card.onPointerEnter(mouse())
        vi.advanceTimersByTime(500)
        expect(card.open.value).toBe(false)
        card.onPointerLeave()
        card.onFocusOut()
        vi.advanceTimersByTime(500)
        card.onFocusIn(focus(true))
        expect(card.open.value).toBe(true)
    })

    it('never opens on a device without hover or for a touch pointer', () => {
        stubHover(false)
        const card = useCard()
        card.onPointerEnter(mouse())
        card.onFocusIn(focus(true))
        vi.advanceTimersByTime(1000)
        expect(card.open.value).toBe(false)
        stubHover(true)
        card.onPointerEnter(mouse('touch'))
        vi.advanceTimersByTime(1000)
        expect(card.open.value).toBe(false)
    })

    it('opens without media query support', () => {
        vi.stubGlobal('matchMedia', undefined)
        const card = useCard()
        card.onFocusIn(focus(true))
        expect(card.open.value).toBe(true)
    })

    it('drops a pending timer when its scope ends', () => {
        const own = effectScope()
        const card = own.run(() => useHoverCard())
        card?.onPointerEnter(mouse())
        own.stop()
        vi.advanceTimersByTime(1000)
        expect(card?.open.value).toBe(false)
    })
})
