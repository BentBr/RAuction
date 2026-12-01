/** The body of a successful call. A failed call has already rejected (see `client.ts`). */
export async function unwrap<T>(call: Promise<{ data?: T }>): Promise<T> {
    const { data } = await call
    if (data === undefined) throw new Error('empty response')
    return data
}
