import { watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'

/** Keep `document.title` at "<page> · <app>" for the current route. */
export function useDocumentTitle(): void {
    const { t } = useI18n()
    const route = useRoute()
    watchEffect(() => {
        const key = route.meta.titleKey
        document.title = key === undefined ? t('app.name') : `${t(key)} · ${t('app.name')}`
    })
}
