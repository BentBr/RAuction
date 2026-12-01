import { readStorage } from './safeStorage'

export type ThemeName = 'light' | 'dark'

export const THEME_STORAGE_KEY = 'rauction.theme'

/** The stored choice, otherwise the system preference (dark when it cannot be read). */
export function resolveInitialTheme(): ThemeName {
    const stored = readStorage(THEME_STORAGE_KEY)
    if (stored === 'light' || stored === 'dark') return stored
    try {
        return window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'
    } catch {
        return 'dark'
    }
}
