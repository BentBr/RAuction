import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/errors'
import RulesetStatus from '@/components/layout/RulesetStatus.vue'

import { respondByPath } from '../helpers/api'
import { ruleset } from '../helpers/fixtures'
import { mountApp, withRuleset } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const NOW = Date.parse('2026-12-01T14:30:00Z')

const ZONE = { locale: 'en-GB', timeZone: 'Europe/Berlin' }

async function mountStatus(options: { lastScanAt?: string | null; nextExpectedAt?: string | null; now?: number } = {}) {
    respondByPath(get, { rulesets: [ruleset('pvp', options)] })
    localStorage.setItem('rauction.ruleset', 'pvp')
    const result = await mountApp(RulesetStatus, {
        route: withRuleset('/deals', 'pvp'),
        props: { now: options.now ?? NOW, zone: ZONE },
    })
    await flushPromises()
    return result
}

const line = async (options: Parameters<typeof mountStatus>[0]) =>
    (await mountStatus(options)).wrapper.get('.ruleset-status').text()

const SCAN = '2026-12-01T14:21:00Z'

describe('RulesetStatus', () => {
    beforeEach(() => {
        get.mockReset()
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('says when the last scan was and when the next update is expected, with a relative hint', async () => {
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T15:23:00Z' })).toBe(
            'Last scan 15:21 · next update expected about 16:23 (in 53 min)',
        )
    })

    it('writes a long wait in hours and minutes', async () => {
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T15:35:00Z' })).toBe(
            'Last scan 15:21 · next update expected about 16:35 (in 1 h 5 min)',
        )
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T16:30:00Z' })).toBe(
            'Last scan 15:21 · next update expected about 17:30 (in 2 h)',
        )
    })

    it('says "any minute" from the expected time until the overdue threshold, without a time in the past', async () => {
        const expected = 'Last scan 15:21 · next update expected any minute'
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T14:30:00Z' })).toBe(expected)
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T14:27:00Z' })).toBe(expected)
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T14:25:00Z' })).toBe(expected)
    })

    it('reports an update overdue by more than five minutes in the warning colour', async () => {
        const { wrapper } = await mountStatus({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T14:24:00Z' })
        expect(wrapper.get('.ruleset-status').text()).toBe('Last scan 15:21 · next update overdue since 15:24')
        expect(wrapper.find('.ruleset-status__overdue').exists()).toBe(true)
    })

    it('gives the full date and the time zone as the title of each time', async () => {
        const { wrapper } = await mountStatus({ lastScanAt: SCAN, nextExpectedAt: '2026-12-01T15:23:00Z' })
        expect(wrapper.get('.ruleset-status__last').attributes('title')).toBe(
            'Tuesday, 1 December 2026 at 15:21:00 CET',
        )
        expect(wrapper.get('.ruleset-status__next').attributes('title')).toBe(
            'Tuesday, 1 December 2026 at 16:23:00 CET',
        )
    })

    it('adds a short date to a time on another day', async () => {
        expect(await line({ lastScanAt: '2026-11-28T14:21:00Z', nextExpectedAt: '2026-12-01T15:23:00Z' })).toBe(
            'Last scan 28 Nov, 15:21 · next update expected about 16:23 (in 53 min)',
        )
    })

    it('shows only the last scan when no update time is known', async () => {
        expect(await line({ lastScanAt: SCAN, nextExpectedAt: null })).toBe('Last scan 15:21')
    })

    it('says there is no scan yet before the first one', async () => {
        expect(await line({ lastScanAt: null })).toBe('No scan yet')
    })

    it('keeps the relative hint current with the clock', async () => {
        vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'], now: NOW })
        respondByPath(get, { rulesets: [ruleset('pvp', { lastScanAt: SCAN, nextExpectedAt: '2026-12-01T15:23:00Z' })] })
        localStorage.setItem('rauction.ruleset', 'pvp')
        const { wrapper } = await mountApp(RulesetStatus, {
            route: withRuleset('/deals', 'pvp'),
            props: { zone: ZONE },
        })
        await flushPromises()
        expect(wrapper.text()).toContain('(in 53 min)')
        await vi.advanceTimersByTimeAsync(60_000)
        expect(wrapper.text()).toContain('(in 52 min)')
    })

    it('shows nothing while the rulesets load or when they failed', async () => {
        get.mockReturnValue(new Promise(() => undefined))
        const loading = await mountApp(RulesetStatus, { route: withRuleset('/deals', 'pvp'), props: { now: NOW } })
        await flushPromises()
        expect(loading.wrapper.find('.ruleset-status').exists()).toBe(false)

        get.mockReset()
        get.mockRejectedValue(new ApiError(500, { code: 'internal', message: 'boom' }))
        const failed = await mountApp(RulesetStatus, { route: withRuleset('/deals', 'pvp'), props: { now: NOW } })
        await flushPromises()
        expect(failed.wrapper.find('.ruleset-status').exists()).toBe(false)
    })
})
