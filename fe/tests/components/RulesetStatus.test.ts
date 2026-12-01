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

async function mountStatus(options: { lastScanAt?: string | null; nextExpectedAt?: string | null } = {}) {
    respondByPath(get, { rulesets: [ruleset('pvp', options)] })
    localStorage.setItem('rauction.ruleset', 'pvp')
    const result = await mountApp(RulesetStatus, { route: withRuleset('/deals', 'pvp') })
    await flushPromises()
    return result
}

describe('RulesetStatus', () => {
    beforeEach(() => {
        get.mockReset()
        vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'], now: NOW })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('says when the last scan was and when the next update is expected, with a relative hint', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-12-01T14:21:00Z',
            nextExpectedAt: '2026-12-01T15:23:00Z',
        })
        const text = wrapper.get('.ruleset-status').text()
        expect(text).toMatch(
            /^Last scan \d{1,2}:\d{2}.* · next update expected about \d{1,2}:\d{2}.* \(in 53 minutes\)$/,
        )
        expect(wrapper.find('.ruleset-status__overdue').exists()).toBe(false)
    })

    it('gives the full date and the time zone as the title of each time', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-12-01T14:21:00Z',
            nextExpectedAt: '2026-12-01T15:23:00Z',
        })
        for (const part of ['.ruleset-status__last', '.ruleset-status__next']) {
            expect(wrapper.get(part).attributes('title')).toMatch(/2026/)
        }
    })

    it('adds a short date to a time on another day', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-11-28T14:21:00Z',
            nextExpectedAt: '2026-12-01T15:23:00Z',
        })
        expect(wrapper.get('.ruleset-status__last').text()).toMatch(/Nov|28/)
    })

    it('reports an update overdue by more than a few minutes in the warning colour', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-12-01T13:21:00Z',
            nextExpectedAt: '2026-12-01T14:10:00Z',
        })
        const overdue = wrapper.get('.ruleset-status__overdue')
        expect(overdue.text()).toMatch(/^next update overdue since \d{1,2}:\d{2}/)
        expect(wrapper.text()).not.toContain('expected about')
    })

    it('still expects an update that is late by only a few minutes', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-12-01T13:21:00Z',
            nextExpectedAt: '2026-12-01T14:27:00Z',
        })
        expect(wrapper.text()).toContain('next update expected about')
        expect(wrapper.find('.ruleset-status__overdue').exists()).toBe(false)
    })

    it('shows only the last scan when no update time is known', async () => {
        const { wrapper } = await mountStatus({ lastScanAt: '2026-12-01T14:21:00Z', nextExpectedAt: null })
        expect(wrapper.get('.ruleset-status').text()).toMatch(/^Last scan \d{1,2}:\d{2}.*$/)
        expect(wrapper.text()).not.toContain('next update')
    })

    it('says there is no scan yet before the first one', async () => {
        const { wrapper } = await mountStatus({ lastScanAt: null })
        expect(wrapper.get('.ruleset-status').text()).toBe('No scan yet')
    })

    it('keeps the relative hint current with the clock', async () => {
        const { wrapper } = await mountStatus({
            lastScanAt: '2026-12-01T14:21:00Z',
            nextExpectedAt: '2026-12-01T15:23:00Z',
        })
        expect(wrapper.text()).toContain('in 53 minutes')
        await vi.advanceTimersByTimeAsync(60_000)
        expect(wrapper.text()).toContain('in 52 minutes')
    })

    it('shows nothing while the rulesets load or when they failed', async () => {
        get.mockReturnValue(new Promise(() => undefined))
        const loading = await mountApp(RulesetStatus, { route: withRuleset('/deals', 'pvp') })
        await flushPromises()
        expect(loading.wrapper.find('.ruleset-status').exists()).toBe(false)

        get.mockReset()
        get.mockRejectedValue(new ApiError(500, { code: 'internal', message: 'boom' }))
        const failed = await mountApp(RulesetStatus, { route: withRuleset('/deals', 'pvp') })
        await flushPromises()
        expect(failed.wrapper.find('.ruleset-status').exists()).toBe(false)
    })
})
