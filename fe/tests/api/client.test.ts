import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const fetchMock = vi.fn<typeof fetch>()

async function loadClient() {
    vi.resetModules()
    vi.stubGlobal('fetch', fetchMock)
    const { client } = await import('@/api/client')
    // The module registry was reset, so the error class must come from the same registry.
    const { ApiError } = await import('@/api/errors')
    return { client, ApiError }
}

function json(body: unknown, status: number): Response {
    return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
}

describe('api client', () => {
    beforeEach(() => {
        fetchMock.mockReset()
    })

    afterEach(() => {
        vi.unstubAllGlobals()
    })

    it('returns the body of a successful call', async () => {
        fetchMock.mockResolvedValue(json({ data: [], meta: { page: 1, size: 50, total: 0 } }, 200))
        const { client } = await loadClient()
        const { data } = await client.GET('/api/v1/markets', { params: { query: { size: 100 } } })
        expect(data?.meta.total).toBe(0)
        const request = fetchMock.mock.calls[0]?.[0]
        expect(request instanceof Request ? request.url : '').toContain('/api/v1/markets?size=100')
    })

    it('rejects with the typed error of an error envelope', async () => {
        fetchMock.mockResolvedValue(
            json({ error: { code: 'invalid_parameter', message: 'size is out of range', param: 'size' } }, 400),
        )
        const { client, ApiError } = await loadClient()
        const call = client.GET('/api/v1/markets', {})
        await expect(call).rejects.toBeInstanceOf(ApiError)
        await expect(call).rejects.toMatchObject({ status: 400, code: 'invalid_parameter', param: 'size' })
    })

    it('maps a response without an envelope to a service error', async () => {
        fetchMock.mockResolvedValue(new Response('<html>bad gateway</html>', { status: 502 }))
        const { client } = await loadClient()
        await expect(client.GET('/api/v1/markets', {})).rejects.toMatchObject({ status: 502, code: 'unavailable' })
    })

    it('maps a client error without an envelope to an internal error', async () => {
        fetchMock.mockResolvedValue(new Response('', { status: 418 }))
        const { client } = await loadClient()
        await expect(client.GET('/api/v1/markets', {})).rejects.toMatchObject({ status: 418, code: 'internal' })
    })
})
