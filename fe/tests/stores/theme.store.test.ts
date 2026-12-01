import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { useThemeStore } from '@/stores/theme'

function systemPrefers(scheme: 'light' | 'dark' | 'unreadable'): void {
    vi.stubGlobal('matchMedia', (query: string) => {
        if (scheme === 'unreadable') throw new Error('no matchMedia')
        return { matches: scheme === 'light' && query.includes('light') }
    })
}

describe('theme store', () => {
    beforeEach(() => {
        setActivePinia(createPinia())
    })
    afterEach(() => {
        vi.unstubAllGlobals()
    })

    it('follows a light system preference on the first visit without storing it', () => {
        systemPrefers('light')
        expect(useThemeStore().theme).toBe('light')
        expect(localStorage.getItem('rauction.theme')).toBeNull()
    })

    it('follows a dark system preference on the first visit', () => {
        systemPrefers('dark')
        expect(useThemeStore().theme).toBe('dark')
    })

    it('is dark when the system preference cannot be read', () => {
        systemPrefers('unreadable')
        expect(useThemeStore().theme).toBe('dark')
    })

    it('prefers the stored choice over the system', () => {
        systemPrefers('light')
        localStorage.setItem('rauction.theme', 'dark')
        expect(useThemeStore().theme).toBe('dark')
    })

    it('ignores a junk stored value', () => {
        systemPrefers('dark')
        localStorage.setItem('rauction.theme', 'blue')
        expect(useThemeStore().theme).toBe('dark')
    })

    it('toggles and persists the choice', () => {
        systemPrefers('dark')
        const store = useThemeStore()
        store.toggle()
        expect(store.theme).toBe('light')
        expect(localStorage.getItem('rauction.theme')).toBe('light')
        store.toggle()
        expect(store.theme).toBe('dark')
        expect(localStorage.getItem('rauction.theme')).toBe('dark')
    })
})
