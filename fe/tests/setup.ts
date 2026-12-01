import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach } from 'vitest'

// Vuetify measures and observes elements that happy-dom does not implement.
class ResizeObserverStub {
    observe(): void {}
    unobserve(): void {}
    disconnect(): void {}
}
globalThis.ResizeObserver = ResizeObserverStub

// Overlays (menus, selects) position themselves against the visual viewport.
Object.defineProperty(window, 'visualViewport', {
    configurable: true,
    value: Object.assign(new EventTarget(), { width: 1024, height: 768, offsetLeft: 0, offsetTop: 0, scale: 1 }),
})

// Unmount every wrapper after its test so overlays do not leak into the next one.
enableAutoUnmount(afterEach)

afterEach(() => {
    document.body.innerHTML = ''
    localStorage.clear()
})
