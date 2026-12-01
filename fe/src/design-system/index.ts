import type { VuetifyOptions } from 'vuetify'

import { vuetifyTheme } from './theme'

/** Dense by default: this is a data tool, not a landing page. */
const defaults: VuetifyOptions['defaults'] = {
    VDataTable: { density: 'compact', hover: true },
    VDataTableServer: { density: 'compact', hover: true },
    VChip: { size: 'small', label: true },
    VBtn: { variant: 'text' },
    VSelect: { density: 'compact', variant: 'outlined', hideDetails: true },
    VTextField: { density: 'compact', variant: 'outlined', hideDetails: true },
    VAlert: { density: 'compact', variant: 'tonal' },
}

export const vuetifyOptions: VuetifyOptions = { theme: vuetifyTheme, defaults }
