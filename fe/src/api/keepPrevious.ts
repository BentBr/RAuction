/**
 * `placeholderData` for list queries whose key is `[name, selection, ...rest]` (the selection is
 * the market or any other choice the whole list depends on). The previous result stays on screen
 * while only `rest` changes (paging, sorting); once the selection changed it is dropped, so the
 * rows of the old selection never show under the new one and the loading state takes over.
 */
export function keepPreviousWhileSame<T>(
    selection: () => unknown,
): (previous: T | undefined, previousQuery: { queryKey: readonly unknown[] } | undefined) => T | undefined {
    return (previous, previousQuery) => (previousQuery?.queryKey[1] === selection() ? previous : undefined)
}
