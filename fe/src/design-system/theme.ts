import type { ThemeDefinition } from 'vuetify'

/**
 * Every colour of the app is defined here, once. Components reference theme colours (Vuetify
 * props or `rgb(var(--v-theme-<name>))`), never literals. `quality-*` are the WoW item quality
 * colours (lifted on the dark surface for legibility); `money-*` colour the coin units;
 * `tooltip-bonus` and `tooltip-flavor` colour the green effect lines and the gold description of an
 * item tooltip; `faction-*` are the Alliance blue, Horde red and Blackwater amber, tuned per theme so the text
 * stays readable on its surface.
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
        'quality-epic': '#bd72f5',
        'quality-legendary': '#ff8000',
        'quality-artifact': '#e6cc80',
        'quality-heirloom': '#00ccff',
        'money-gold': '#ffd24a',
        'money-silver': '#c9d1dc',
        'money-copper': '#d98c5f',
        'faction-alliance': '#5b9cf5',
        'faction-horde': '#ef6b5f',
        'faction-neutral': '#e6b34a',
        'tooltip-bonus': '#4cd964',
        'tooltip-flavor': '#f2c75c',
    },
    variables: {
        'border-color': '#ffffff',
        'border-opacity': 0.1,
        'high-emphasis-opacity': 0.92,
        'medium-emphasis-opacity': 0.68,
        'disabled-opacity': 0.4,
    },
}

const light: ThemeDefinition = {
    dark: false,
    colors: {
        background: '#f4f5f7',
        surface: '#ffffff',
        'surface-bright': '#ffffff',
        'surface-light': '#eceef2',
        'surface-variant': '#dfe3e9',
        'on-surface-variant': '#4a5361',
        primary: '#8a6400',
        'on-primary': '#ffffff',
        secondary: '#566176',
        error: '#b3261e',
        info: '#16609e',
        success: '#17683a',
        warning: '#7d5200',
        'quality-poor': '#5f5f5f',
        'quality-common': '#3a3a3a',
        'quality-uncommon': '#167000',
        'quality-rare': '#0b5cc9',
        'quality-epic': '#7a2fc0',
        'quality-legendary': '#9c4d00',
        'quality-artifact': '#7a5f12',
        'quality-heirloom': '#00698a',
        'money-gold': '#7a5700',
        'money-silver': '#4f5966',
        'money-copper': '#8a4a26',
        'faction-alliance': '#1b5fc2',
        'faction-horde': '#b3261e',
        'faction-neutral': '#7d5200',
        'tooltip-bonus': '#17683a',
        'tooltip-flavor': '#7a5700',
    },
}

export const vuetifyTheme = {
    defaultTheme: 'dark',
    themes: { dark, light },
}
