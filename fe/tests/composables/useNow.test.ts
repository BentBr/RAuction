import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { NOW_REFRESH_MS, useNow } from '@/composables/useNow'

import { useComposable } from '../helpers/setup-composable'

describe('useNow', () => {
    beforeEach(() => {
        vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] })
        vi.setSystemTime(Date.parse('2026-12-01T23:59:30Z'))
    })

    afterEach(() => {
        vi.useRealTimers()
    })

    it('reads the clock again every minute, so a page open across midnight sees the new day', async () => {
        const { result, wrapper } = await useComposable(() => useNow())
        expect(new Date(result.value).toISOString()).toBe('2026-12-01T23:59:30.000Z')
        await vi.advanceTimersByTimeAsync(NOW_REFRESH_MS)
        expect(new Date(result.value).toISOString()).toBe('2026-12-02T00:00:30.000Z')
        wrapper.unmount()
    })

    it('prefers a given time and stops ticking when the component goes away', async () => {
        const { result, wrapper } = await useComposable(() => useNow(() => 5))
        expect(result.value).toBe(5)
        wrapper.unmount()
        expect(vi.getTimerCount()).toBe(0)
    })
})
