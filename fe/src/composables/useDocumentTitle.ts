import { watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'

import { usePageTitleStore } from '@/stores/pageTitle'

/** Keep `document.title` at "<page> · <app>" for the current route. */
export function useDocumentTitle(): void {
    const { t } = useI18n()
    const route = useRoute()
    const page = usePageTitleStore()
    watchEffect(() => {
        const key = route.meta.titleKey
        const title = page.title ?? (key === undefined ? null : t(key))
        document.title = title === null ? t('app.name') : `${title}${t('common.separator')}${t('app.name')}`
    })
}
