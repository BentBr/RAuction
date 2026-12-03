import { useQuery } from '@tanstack/vue-query'
import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { rulesetsRecheckMs, useRulesets } from '@/api/hooks/rulesets'

import { ruleset } from '../helpers/fixtures'
import { useComposable } from '../helpers/setup-composable'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const NOW = Date.parse('2026-12-01T18:33:00Z')
const MINUTE = 60_000

describe('rulesetsRecheckMs', () => {
    it('waits until a minute after the earliest expected update', () => {
        const rulesets = [
            ruleset('pvp', { nextExpectedAt: '2026-12-01T19:17:00Z' }),
            ruleset('normal', { nextExpectedAt: '2026-12-01T18:50:00Z' }),
        ]
        expect(rulesetsRecheckMs(rulesets, NOW)).toBe(18 * MINUTE)
    })

    it('asks every minute once the update is overdue, however long', () => {
        const rulesets = [ruleset('pvp', { nextExpectedAt: '2026-12-01T08:17:00Z' })]
        expect(rulesetsRecheckMs(rulesets, NOW)).toBe(MINUTE)
    })

    it('never asks more often than once a minute around the due time', () => {
        const rulesets = [ruleset('pvp', { nextExpectedAt: '2026-12-01T18:32:30Z' })]
        expect(rulesetsRecheckMs(rulesets, NOW)).toBe(MINUTE)
    })

    it('ignores rulesets without an expected update and unreadable times', () => {
        const rulesets = [
            ruleset('hardcore'),
            ruleset('rp', { nextExpectedAt: 'soon' }),
            ruleset('pvp', { nextExpectedAt: '2026-12-01T18:42:00Z' }),
        ]
        expect(rulesetsRecheckMs(rulesets, NOW)).toBe(10 * MINUTE)
    })

    it.each([[[]], [[ruleset('hardcore')]]])('looks every five minutes while nothing is expected', (rulesets) => {
        expect(rulesetsRecheckMs(rulesets, NOW)).toBe(5 * MINUTE)
    })
})

describe('useRulesets', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ now: NOW })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    const answer = (lastScanAt: string, nextExpectedAt: string) =>
        Promise.resolve({ data: { data: [ruleset('pvp', { lastScanAt, nextExpectedAt })] } })

    async function settle() {
        await vi.advanceTimersByTimeAsync(0)
        await flushPromises()
    }

    it('asks again while the update is overdue and shows the scan once it arrived', async () => {
        get.mockImplementation(() => answer('2026-12-01T08:29:00Z', '2026-12-01T09:17:00Z'))
        const { result } = await useComposable(useRulesets)
        await settle()
        expect(get).toHaveBeenCalledTimes(1)

        await vi.advanceTimersByTimeAsync(MINUTE)
        await settle()
        expect(get).toHaveBeenCalledTimes(2)

        get.mockImplementation(() => answer('2026-12-01T18:29:00Z', '2026-12-01T19:17:00Z'))
        await vi.advanceTimersByTimeAsync(MINUTE)
        await settle()
        expect(get).toHaveBeenCalledTimes(3)
        expect(result.data.value?.[0]?.last_scan_at).toBe('2026-12-01T18:29:00Z')

        await vi.advanceTimersByTimeAsync(10 * MINUTE)
        await settle()
        expect(get, 'the next update is 44 minutes away').toHaveBeenCalledTimes(3)
    })

    it('waits for the expected update instead of asking every minute', async () => {
        get.mockImplementation(() => answer('2026-12-01T18:29:00Z', '2026-12-01T19:17:00Z'))
        await useComposable(useRulesets)
        await settle()

        await vi.advanceTimersByTimeAsync(44 * MINUTE)
        await settle()
        expect(get).toHaveBeenCalledTimes(1)

        await vi.advanceTimersByTimeAsync(MINUTE)
        await settle()
        expect(get).toHaveBeenCalledTimes(2)
    })

    it('refreshes the data that depends on the scans when a new scan arrived, and only then', async () => {
        const items = vi.fn(() => Promise.resolve(['row']))
        const categories = vi.fn(() => Promise.resolve(['class']))
        get.mockImplementation(() => answer('2026-12-01T08:29:00Z', '2026-12-01T09:17:00Z'))
        await useComposable(() => {
            useQuery({ queryKey: ['rulesetItems', 'pvp'], queryFn: items })
            useQuery({ queryKey: ['categories'], queryFn: categories })
            return useRulesets()
        })
        await settle()
        expect(items).toHaveBeenCalledTimes(1)

        await vi.advanceTimersByTimeAsync(MINUTE)
        await settle()
        expect(items, 'the same scan as before').toHaveBeenCalledTimes(1)

        get.mockImplementation(() => answer('2026-12-01T18:29:00Z', '2026-12-01T19:17:00Z'))
        await vi.advanceTimersByTimeAsync(MINUTE)
        await settle()
        expect(items).toHaveBeenCalledTimes(2)
        expect(categories, 'the categories do not change with a scan').toHaveBeenCalledTimes(1)
    })
})
