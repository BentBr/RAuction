import { watchEffect } from 'vue'
import { useTheme } from 'vuetify'

import { useThemeStore } from '@/stores/theme'

/**
 * Put the chosen theme on Vuetify and on the document: the page background and the browser
 * theme colour follow the theme's background. The first paint is covered by
 * `public/theme-init.js`, which sets the same colours from the stored choice before the app loads.
 */
export function useApplyTheme(): void {
    const store = useThemeStore()
    const vuetify = useTheme()
    watchEffect(() => {
        vuetify.global.name.value = store.theme
        const background = vuetify.current.value.colors['background']
        if (typeof background !== 'string') return
        document.documentElement.style.backgroundColor = background
        document.querySelectorAll('meta[name="theme-color"]').forEach((meta) => {
            meta.setAttribute('content', background)
        })
    })
}
