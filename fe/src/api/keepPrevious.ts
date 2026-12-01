/** The selection of a list query as one comparable key: every choice the whole list depends on. */
export function selectionKey(...parts: unknown[]): string {
    return JSON.stringify(parts)
}

/**
 * `placeholderData` for list queries whose key is `[name, selection, paging]`, where `selection` is
 * a `selectionKey` of everything but the paging (market, ruleset, filters, sort, variant). The
 * previous page stays on screen only while the page or its size change; once the selection
 * changed it is dropped, so rows of an old selection never show under a new one and the loading
 * state takes over.
 *
 * The selection is a value, not a getter: build the query options in a function that reads the
 * current selection (`useQuery(() => ({ ... }))`), so every selection gets a new placeholder
 * function. TanStack Query reuses the placeholder of the previous result when the function is the
 * same one, which would carry old rows over a selection change that happens while a request is in
 * flight.
 */
export function keepPreviousWhileSame<T>(
    selection: unknown,
): (previous: T | undefined, previousQuery: { queryKey: readonly unknown[] } | undefined) => T | undefined {
    return (previous, previousQuery) => (previousQuery?.queryKey[1] === selection ? previous : undefined)
}
