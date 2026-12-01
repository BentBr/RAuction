import type { ThemeDefinition } from 'vuetify'

/**
 * Every colour of the app is defined here, once. Components reference theme colours (Vuetify
 * props or `rgb(var(--v-theme-<name>))`), never literals. `quality-*` are the WoW item quality
 * colours (lifted on the dark surface for legibility); `money-*` colour the coin units.
 */
const dark: ThemeDefinition = {
    dark: true,
    colors: {
        background: '#0f1114',
        surface: '#171a1f',
        'surface-bright': '#232830',
        'surface-light': '#1d2127',
        'surface-variant': '#2b313a',
        'on-surface-variant': '#a9b1bd',
        primary: '#e5b93c',
        'on-primary': '#1a1405',
        secondary: '#7d8aa0',
        error: '#ef6b5f',
        info: '#5aa9e6',
        success: '#5cc28a',
        warning: '#e0a24a',
        'quality-poor': '#9d9d9d',
        'quality-common': '#e6e6e6',
        'quality-uncommon': '#1eff00',
        'quality-rare': '#4a9bff',
        'quality-epic': '#b05cf0',
        'quality-legendary': '#ff8000',
        'quality-artifact': '#e6cc80',
        'quality-heirloom': '#00ccff',
        'money-gold': '#ffd24a',
        'money-silver': '#c9d1dc',
        'money-copper': '#d98c5f',
    },
    variables: {
        'border-color': '#ffffff',
        'border-opacity': 0.1,
        'high-emphasis-opacity': 0.92,
        'medium-emphasis-opacity': 0.68,
        'disabled-opacity': 0.4,
    },
}

export const vuetifyTheme = {
    defaultTheme: 'dark',
    themes: { dark },
}
