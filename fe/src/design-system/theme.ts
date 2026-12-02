import type { ThemeDefinition } from 'vuetify'

import type { QualityTokens } from '@/utils/quality'

type Colors = QualityTokens & Record<string, string>

/**
 * Every colour of the app is defined here, once. Components reference theme colours (Vuetify
 * props or `rgb(var(--v-theme-<name>))`), never literals. `quality-*` are the WoW item quality
 * colours (lifted on the dark surface for legibility); `money-*` colour the coin units;
 * `tooltip-*` colour the item tooltip, which is dark in both themes like the game's (the same values in
 * each theme; their contrast is checked against `tooltip-surface`); `faction-*` are the Alliance blue, Horde red and Blackwater amber, tuned per theme so the text
 * stays readable on its surface. Every quality of `QUALITIES` has both of its colours in each theme
 * (`QualityTokens`; `typecheck` fails on a missing one).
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
        'tooltip-surface': '#080a14',
        'tooltip-border': '#a0a0a0',
        'tooltip-text': '#ffffff',
        'tooltip-muted': '#9d9d9d',
        'tooltip-gold': '#ffd100',
        'tooltip-bonus': '#1eff00',
        'tooltip-quality-poor': '#9d9d9d',
        'tooltip-quality-common': '#ffffff',
        'tooltip-quality-uncommon': '#1eff00',
        'tooltip-quality-rare': '#2a8bf5',
        'tooltip-quality-epic': '#b160f0',
        'tooltip-quality-legendary': '#ff8000',
        'tooltip-quality-artifact': '#e6cc80',
        'tooltip-quality-heirloom': '#00ccff',
        'tooltip-coin-gold': '#ffd100',
        'tooltip-coin-silver': '#c7c7cf',
        'tooltip-coin-copper': '#b87333',
    } satisfies Colors,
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
        'tooltip-surface': '#080a14',
        'tooltip-border': '#a0a0a0',
        'tooltip-text': '#ffffff',
        'tooltip-muted': '#9d9d9d',
        'tooltip-gold': '#ffd100',
        'tooltip-bonus': '#1eff00',
        'tooltip-quality-poor': '#9d9d9d',
        'tooltip-quality-common': '#ffffff',
        'tooltip-quality-uncommon': '#1eff00',
        'tooltip-quality-rare': '#2a8bf5',
        'tooltip-quality-epic': '#b160f0',
        'tooltip-quality-legendary': '#ff8000',
        'tooltip-quality-artifact': '#e6cc80',
        'tooltip-quality-heirloom': '#00ccff',
        'tooltip-coin-gold': '#ffd100',
        'tooltip-coin-silver': '#c7c7cf',
        'tooltip-coin-copper': '#b87333',
    } satisfies Colors,
}

export const vuetifyTheme = {
    defaultTheme: 'dark',
    themes: { dark, light },
}
