import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { LocationQuery } from 'vue-router'

import { readStorage, writeStorage } from '@/utils/safeStorage'

const STORAGE_KEY = 'rauction.listSearch'

/** The list pages whose search is remembered, by route name. */
export const LIST_PAGES = ['deals', 'items'] as const
export type ListPage = (typeof LIST_PAGES)[number]

/** A list page's search: its query without the ruleset, and the ruleset it was made in. */
export interface StoredSearch {
    ruleset: string | null
    query: Record<string, string | string[]>
}

interface Stored {
    last: ListPage | null
    searches: Partial<Record<ListPage, StoredSearch>>
}

export function isListPage(name: unknown): name is ListPage {
    return LIST_PAGES.some((page) => page === name)
}

/** The query as it is stored: text values only (a repeated key keeps its texts), no empty ones. */
export function storableQuery(query: LocationQuery, without: string): StoredSearch['query'] {
    const kept: StoredSearch['query'] = {}
    for (const [key, value] of Object.entries(query)) {
        if (key === without) continue
        if (typeof value === 'string') kept[key] = value
        else if (Array.isArray(value)) {
            const texts = value.filter((entry): entry is string => typeof entry === 'string')
            if (texts.length > 0) kept[key] = texts
        }
    }
    return kept
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function readSearch(raw: unknown): StoredSearch | null {
    if (!isRecord(raw) || !isRecord(raw['query'])) return null
    const ruleset = typeof raw['ruleset'] === 'string' ? raw['ruleset'] : null
    return { ruleset, query: storableQuery(raw['query'] as LocationQuery, '') }
}

/** What an earlier visit stored; anything unreadable counts as nothing stored. */
function readStored(): Stored {
    const empty: Stored = { last: null, searches: {} }
    const text = readStorage(STORAGE_KEY)
    if (text === null) return empty
    try {
        const raw: unknown = JSON.parse(text)
        if (!isRecord(raw)) return empty
        const searches: Stored['searches'] = {}
        const stored = isRecord(raw['searches']) ? raw['searches'] : {}
        for (const page of LIST_PAGES) {
            const search = readSearch(stored[page])
            if (search !== null) searches[page] = search
        }
        return { last: isListPage(raw['last']) ? raw['last'] : null, searches }
    } catch {
        return empty
    }
}

/**
 * The last search of each list page (suggested buys, item list) and which of them was open last,
 * kept across pages and visits, so a list can be reopened as it was left.
 */
export const useListSearchStore = defineStore('listSearch', () => {
    const initial = readStored()
    const last = ref<ListPage | null>(initial.last)
    const searches = ref<Stored['searches']>(initial.searches)

    /** Remember `query` as the search of `page`, made in `ruleset`, and `page` as the list open last. */
    function record(page: ListPage, ruleset: string | null, query: StoredSearch['query']): void {
        last.value = page
        searches.value = { ...searches.value, [page]: { ruleset, query } }
        writeStorage(STORAGE_KEY, JSON.stringify({ last: last.value, searches: searches.value }))
    }

    return { last, searches, record }
})
