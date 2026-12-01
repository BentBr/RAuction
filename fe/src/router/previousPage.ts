import { type Ref, shallowRef } from 'vue'
import { START_LOCATION, type Router } from 'vue-router'

const previousByRouter = new WeakMap<Router, Ref<string | null>>()

function holder(router: Router): Ref<string | null> {
    const found = previousByRouter.get(router)
    if (found !== undefined) return found
    const created = shallowRef<string | null>(null)
    previousByRouter.set(router, created)
    return created
}

/**
 * Remember the address of the page the user came from: on a move to another path the address being
 * left (with its query), so a page can link back to it with the filters it had. Changes of the
 * query on one page do not count, they are the page editing its own address.
 */
export function trackPreviousPage(router: Router): void {
    router.afterEach((to, from, failure) => {
        if (failure || from === START_LOCATION || to.path === from.path) return
        holder(router).value = from.fullPath
    })
}

/** The address of the page the user came from, if the app navigated from one; reactive. */
export function previousPage(router: Router): string | null {
    return holder(router).value
}
