import { aliases, mdi } from 'vuetify/iconsets/mdi-svg'
import { createVuetify } from 'vuetify'
import 'vuetify/styles'

import { vuetifyOptions } from '@/design-system'
import { resolveInitialTheme } from '@/utils/theme'

/** The Vuetify instance of the app: the stored or system theme, dense defaults, SVG icons (no font download). */
export const vuetify = createVuetify({
    ...vuetifyOptions,
    theme: { ...vuetifyOptions.theme, defaultTheme: resolveInitialTheme() },
    icons: { defaultSet: 'mdi', aliases, sets: { mdi } },
})
