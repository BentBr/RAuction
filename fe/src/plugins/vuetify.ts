import { aliases, mdi } from 'vuetify/iconsets/mdi-svg'
import { createVuetify } from 'vuetify'
import 'vuetify/styles'

import { vuetifyOptions } from '@/design-system'

/** The Vuetify instance of the app: dark theme, dense defaults, SVG icons (no font download). */
export const vuetify = createVuetify({
    ...vuetifyOptions,
    icons: { defaultSet: 'mdi', aliases, sets: { mdi } },
})
