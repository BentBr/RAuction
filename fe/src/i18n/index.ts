import { createI18n } from 'vue-i18n'

import en from './en'

/** A fresh i18n instance (English only). */
export function createAppI18n() {
    return createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages: { en } })
}
