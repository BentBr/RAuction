import { VueQueryPlugin } from '@tanstack/vue-query'
import { createPinia } from 'pinia'
import { createApp } from 'vue'

import { queryClient } from './api/queryClient'
import App from './App.vue'
import './design-system/global.css'
import { createAppI18n } from './i18n'
import { vuetify } from './plugins/vuetify'
import { router } from './router'

createApp(App)
    .use(createPinia())
    .use(router)
    .use(createAppI18n())
    .use(vuetify)
    .use(VueQueryPlugin, { queryClient })
    .mount('#app')
