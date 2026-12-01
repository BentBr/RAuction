import { onScopeDispose, watchEffect } from 'vue'

import { usePageTitleStore } from '@/stores/pageTitle'

/** Title the document after the page's own subject (`null` keeps the route's name) while the page is shown. */
export function usePageTitle(title: () => string | null): void {
    const store = usePageTitleStore()
    watchEffect(() => {
        store.title = title()
    })
    onScopeDispose(() => {
        store.title = null
    })
}
