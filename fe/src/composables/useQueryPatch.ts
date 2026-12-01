import { type LocationQuery, type Router, useRoute, useRouter } from 'vue-router'

/** The query being navigated to, per router, so every writer of a page sees the others' pending changes. */
const pendingByRouter = new WeakMap<Router, LocationQuery>()

/**
 * Replace the URL query as a function of the query as it will be, not as the router shows it yet.
 * The pending query is shared by every caller on the same router: two components of a page (a table
 * and its filters) that change the URL in the same moment both land, instead of the second
 * overwriting the first. Every writer of the query goes through here. A writer only changes the
 * route it was created on; once the route differs its writes are dropped.
 */
export function useQueryPatch() {
    const route = useRoute()
    const router = useRouter()
    const path = route.path

    /** The query a change would start from: the one being navigated to, else the current one. */
    function current(): LocationQuery {
        return pendingByRouter.get(router) ?? route.query
    }

    async function replaceQuery(build: (query: LocationQuery) => LocationQuery): Promise<void> {
        // A write belongs to the page it was made on: one that comes late (a pending value flushed as
        // its field goes away) must not put its parameter into the page the user moved to.
        if (route.path !== path) return
        const next = build(current())
        pendingByRouter.set(router, next)
        try {
            await router.replace({ query: next })
        } finally {
            if (pendingByRouter.get(router) === next) pendingByRouter.delete(router)
        }
    }

    return { current, replaceQuery }
}

/** The query without the given keys. */
export function withoutKeys(query: LocationQuery, keys: readonly string[]): LocationQuery {
    return Object.fromEntries(Object.entries(query).filter(([key]) => !keys.includes(key)))
}
