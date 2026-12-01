import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import ItemIcon from '@/components/common/ItemIcon.vue'
import TimeText from '@/components/common/TimeText.vue'
import { ApiError } from '@/api/errors'

import { mountApp } from '../helpers/mount'

describe('ItemIcon', () => {
    it('shows the icon with a quality coloured border', async () => {
        const url = 'https://render.worldofwarcraft.com/icons/56/inv_sword_01.jpg'
        const { wrapper } = await mountApp(ItemIcon, { props: { url, quality: 'EPIC' } })
        expect(wrapper.find('img').attributes('src')).toBe(url)
        expect(wrapper.attributes('style')).toContain('var(--v-theme-quality-epic)')
    })

    it.each([null, ''])('shows a placeholder for the url %j', async (url) => {
        const { wrapper } = await mountApp(ItemIcon, { props: { url, quality: null } })
        expect(wrapper.find('img').exists()).toBe(false)
        expect(wrapper.find('.item-icon__placeholder').exists()).toBe(true)
        expect(wrapper.attributes('style')).toContain('var(--v-theme-quality-common)')
    })
})

describe('TimeText', () => {
    beforeEach(() => {
        vi.useFakeTimers({ toFake: ['Date'] })
        vi.setSystemTime(new Date('2026-12-01T01:05:00Z'))
    })

    afterEach(() => {
        vi.useRealTimers()
    })

    it('shows the time with a machine readable value and the relative time as title', async () => {
        const { wrapper } = await mountApp(TimeText, { props: { iso: '2026-12-01T01:00:00Z' } })
        const time = wrapper.get('time')
        expect(time.attributes('datetime')).toBe('2026-12-01T01:00:00Z')
        expect(time.attributes('title')).toMatch(/ago/)
        expect(time.text()).toMatch(/2026/)
    })

    it.each([null, undefined])('shows a dash for %s', async (iso) => {
        const { wrapper } = await mountApp(TimeText, { props: { iso } })
        expect(wrapper.find('time').exists()).toBe(false)
        expect(wrapper.text()).toBe('—')
    })
})

describe('ApiErrorAlert', () => {
    it('translates the error code and offers a retry for an unavailable service', async () => {
        const error = new ApiError(503, { code: 'unavailable', message: 'down' })
        const { wrapper } = await mountApp(ApiErrorAlert, { props: { error } })
        expect(wrapper.text()).toContain('The service is unavailable')
        await wrapper.get('button').trigger('click')
        expect(wrapper.emitted('retry')).toHaveLength(1)
    })

    it.each([
        [404, 'not_found', 'Not found.'],
        [400, 'invalid_parameter', 'a parameter is out of range'],
    ] as const)('offers no retry for a %i answer, which a retry cannot fix', async (status, code, text) => {
        const error = new ApiError(status, { code, message: 'x' })
        const { wrapper } = await mountApp(ApiErrorAlert, { props: { error } })
        expect(wrapper.text()).toContain(text)
        expect(wrapper.find('button').exists()).toBe(false)
    })

    it('has a generic text for a network failure', async () => {
        const { wrapper } = await mountApp(ApiErrorAlert, { props: { error: new TypeError('Failed to fetch') } })
        expect(wrapper.text()).toContain('could not be completed')
    })
})
