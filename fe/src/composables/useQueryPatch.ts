import { type LocationQuery, useRoute, useRouter } from 'vue-router'

/**
 * Replace the URL query as a function of the query as it will be, not as the router shows it yet:
 * two changes made before the first navigation finished (two fields committed in the same
 * moment) both land instead of the second one overwriting the first.
 */
export function useQueryPatch() {
    const route = useRoute()
    const router = useRouter()
    let pending: LocationQuery | null = null

    /** The query a change would start from: the one being navigated to, else the current one. */
    function current(): LocationQuery {
        return pending ?? route.query
    }

    async function replaceQuery(build: (query: LocationQuery) => LocationQuery): Promise<void> {
        const next = build(current())
        pending = next
        try {
            await router.replace({ query: next })
        } finally {
            if (pending === next) pending = null
        }
    }

    return { current, replaceQuery }
}
