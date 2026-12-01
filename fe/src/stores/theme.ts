import { defineStore } from 'pinia'
import { ref } from 'vue'

import { writeStorage } from '@/utils/safeStorage'
import { resolveInitialTheme, THEME_STORAGE_KEY, type ThemeName } from '@/utils/theme'

/** The colour theme: the stored choice, on a first visit the system preference. */
export const useThemeStore = defineStore('theme', () => {
    const theme = ref<ThemeName>(resolveInitialTheme())

    function setTheme(next: ThemeName): void {
        theme.value = next
        writeStorage(THEME_STORAGE_KEY, next)
    }

    function toggle(): void {
        setTheme(theme.value === 'dark' ? 'light' : 'dark')
    }

    return { theme, setTheme, toggle }
})
