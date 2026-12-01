import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { networkMillis, useHealth } from '@/api/hooks/health'

import { health } from '../helpers/fixtures'
import { useComposable } from '../helpers/setup-composable'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

describe('networkMillis', () => {
    it('is the round trip minus the server time', () => {
        expect(networkMillis(30, 2500)).toBe(27.5)
    })

    it('is zero when the server time exceeds the round trip', () => {
        expect(networkMillis(1, 5000)).toBe(0)
    })

    it.each([
        [Number.NaN, 1000],
        [10, Number.NaN],
        [Number.POSITIVE_INFINITY, 1000],
        [10, undefined as unknown as number],
    ])('is null for the non-finite timings %s and %s', (roundTrip, serverUs) => {
        expect(networkMillis(roundTrip, serverUs)).toBeNull()
    })

    it('is the whole round trip when the server took no time', () => {
        expect(networkMillis(12, 0)).toBe(12)
    })
})

describe('useHealth', () => {
    beforeEach(() => {
        get.mockReset()
    })
    afterEach(() => {
        vi.restoreAllMocks()
    })

    it('returns the envelope as received with the measured timings', async () => {
        const envelope = { data: health({ server_duration_us: 4000 }) }
        let clock = 100
        vi.spyOn(performance, 'now').mockImplementation(() => clock)
        get.mockImplementation(() => {
            clock += 30
            return Promise.resolve({ data: envelope })
        })
        const { result } = await useComposable(useHealth)
        await vi.waitFor(() => {
            expect(result.data.value).toBeDefined()
        })
        expect(get).toHaveBeenCalledWith('/api/v1/health')
        expect(result.data.value?.body).toEqual(envelope)
        expect(result.data.value?.health).toEqual(envelope.data)
        expect(result.data.value?.roundTripMs).toBe(30)
        expect(result.data.value?.networkMs).toBe(26)
    })

    it('reports a failed request without retrying it', async () => {
        get.mockRejectedValue(new Error('offline'))
        const { result } = await useComposable(useHealth)
        await flushPromises()
        await vi.waitFor(() => {
            expect(result.error.value).toBeInstanceOf(Error)
        })
        expect(get).toHaveBeenCalledTimes(1)
    })
})
