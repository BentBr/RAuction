import { useRoute } from 'vue-router'

/**
 * Where the user is, without the query and the hash: a page and, for `/items/:itemId`, the item.
 * A debounced field compares it when its value is due, to drop a value typed on another page.
 */
export function useRouteKey(): () => string {
    const route = useRoute()
    return () => route.path
}
