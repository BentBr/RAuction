import { vi } from 'vitest'

/** Make `window.matchMedia` answer as a device with (or without) a hovering pointer. */
export function stubHover(hover: boolean): void {
    vi.stubGlobal('matchMedia', (query: string) => ({
        matches: hover && query === '(hover: hover)',
        media: query,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
        addListener: () => undefined,
        removeListener: () => undefined,
    }))
}
