import type { LocationQuery, Router } from 'vue-router'

import { RULESET_SCOPED_QUERY } from '@/composables/useRulesetQueryReset'
import { isListPage, type ListPage, storableQuery, type StoredSearch, useListSearchStore } from '@/stores/listSearch'
import { useRulesetStore } from '@/stores/ruleset'
import { RULESET_QUERY, rulesetParam } from '@/utils/rulesetParam'

/**
 * The remembered search of `page` as it applies in `ruleset`: a search made in another ruleset
 * loses the keys that belong to one ruleset's lists (its page and factions), the filters stay.
 */
export function rememberedSearch(page: ListPage, ruleset: string | null): StoredSearch['query'] {
    const stored = useListSearchStore().searches[page]
    if (stored === undefined) return {}
    if (stored.ruleset === ruleset) return stored.query
    return Object.fromEntries(
        Object.entries(stored.query).filter(([key]) => !RULESET_SCOPED_QUERY.some((scoped) => scoped === key)),
    )
}

function hasSearch(query: LocationQuery): boolean {
    return Object.keys(query).some((key) => key !== RULESET_QUERY)
}

/**
 * Remember each list page's search and bring it back. Every address a list page settles on is
 * recorded. A list page entered without any search (from another page, or as the first page of a
 * visit) opens with the search it was left with, so the navigation links and a bookmark of the
 * plain page return to it. An address that carries a search is taken as it is, and so is a move to
 * the plain address on the list page itself: that is how its search is cleared.
 */
export function rememberListSearch(router: Router): void {
    router.beforeEach((to, from) => {
        if (!isListPage(to.name) || to.path === from.path || hasSearch(to.query)) return true
        const ruleset = rulesetParam(to.query) ?? useRulesetStore().rulesetKey
        const remembered = rememberedSearch(to.name, ruleset)
        if (Object.keys(remembered).length === 0) return true
        return { path: to.path, query: { ...remembered, ...to.query }, hash: to.hash, replace: true }
    })
    router.afterEach((to, _from, failure) => {
        if (failure || !isListPage(to.name)) return
        useListSearchStore().record(to.name, rulesetParam(to.query), storableQuery(to.query, RULESET_QUERY))
    })
}
