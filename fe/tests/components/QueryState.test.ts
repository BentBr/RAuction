import { describe, expect, it } from 'vitest'

import QueryState from '@/components/common/QueryState.vue'
import { ApiError } from '@/api/errors'

import { mountApp } from '../helpers/mount'

interface Props {
    error?: unknown
    pending?: boolean
    fetching?: boolean
    empty?: boolean
    hasData?: boolean
}

async function render(props: Props) {
    const { wrapper } = await mountApp(QueryState, { props: { emptyText: 'Nothing here.', ...props } })
    return wrapper
}

const content = '<p class="content">rows</p>'

describe('QueryState', () => {
    async function renderWithSlot(props: Props) {
        const { wrapper } = await mountApp(QueryState, {
            props: { emptyText: 'Nothing here.', ...props },
            slots: { default: content },
        })
        return wrapper
    }

    it('shows the content once data is there', async () => {
        const wrapper = await renderWithSlot({})
        expect(wrapper.find('.content').exists()).toBe(true)
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('Nothing here.')
    })

    it('shows only a loading indicator while there is no data yet', async () => {
        const wrapper = await renderWithSlot({ pending: true, fetching: true })
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
        expect(wrapper.find('.content').exists()).toBe(false)
        expect(wrapper.text()).not.toContain('Nothing here.')
    })

    it('keeps the content and shows a progress bar while refetching', async () => {
        const wrapper = await renderWithSlot({ fetching: true })
        expect(wrapper.find('.content').exists()).toBe(true)
        expect(wrapper.find('[role="progressbar"]').exists()).toBe(true)
    })

    it('shows the empty text when there is nothing to list', async () => {
        const wrapper = await renderWithSlot({ empty: true })
        expect(wrapper.text()).toContain('Nothing here.')
        expect(wrapper.find('.content').exists()).toBe(false)
    })

    it('shows the error with a retry and never the empty text or the content', async () => {
        const error = new ApiError(503, { code: 'unavailable', message: 'down' })
        const wrapper = await renderWithSlot({ error, empty: true })
        expect(wrapper.find('[role="alert"]').text()).toContain('The service is unavailable')
        expect(wrapper.text()).not.toContain('Nothing here.')
        expect(wrapper.find('.content').exists()).toBe(false)
        await wrapper.get('button').trigger('click')
        expect(wrapper.emitted('retry')).toHaveLength(1)
    })

    it('keeps the data and warns compactly when a refetch fails over data', async () => {
        const error = new ApiError(503, { code: 'unavailable', message: 'down' })
        const wrapper = await renderWithSlot({ error, hasData: true })
        expect(wrapper.find('.content').exists()).toBe(true)
        const alert = wrapper.get('[role="alert"]')
        expect(alert.text()).toContain('Could not refresh. Showing the last loaded data.')
        expect(alert.text()).not.toContain('The service is unavailable')
        await alert.get('button').trigger('click')
        expect(wrapper.emitted('retry')).toHaveLength(1)
    })

    it('shows the full error without data even when hasData is false', async () => {
        const error = new ApiError(503, { code: 'unavailable', message: 'down' })
        const wrapper = await renderWithSlot({ error, hasData: false })
        expect(wrapper.find('.content').exists()).toBe(false)
        expect(wrapper.get('[role="alert"]').text()).toContain('The service is unavailable')
    })

    it('shows nothing for an empty result without an empty text', async () => {
        const { wrapper } = await mountApp(QueryState, { props: { empty: true }, slots: { default: content } })
        expect(wrapper.find('p').exists()).toBe(false)
        expect(wrapper.find('.content').exists()).toBe(false)
    })

    it('renders without a slot', async () => {
        const wrapper = await render({})
        expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    })

    describe('retry', () => {
        const buttons = (wrapper: Awaited<ReturnType<typeof render>>) => wrapper.findAll('[role="alert"] button')

        it.each([
            [503, 'unavailable', true],
            [500, 'internal', true],
            [400, 'invalid_parameter', false],
            [404, 'not_found', false],
        ] as const)('for a %i answer offers a retry: %s', async (status, code, offered) => {
            const wrapper = await render({ error: new ApiError(status, { code, message: 'x' }) })
            expect(buttons(wrapper)).toHaveLength(offered ? 1 : 0)
            expect(wrapper.find('[role="alert"]').exists()).toBe(true)
        })

        it('offers a retry for an error that is not an API answer', async () => {
            const wrapper = await render({ error: new TypeError('network') })
            expect(buttons(wrapper)).toHaveLength(1)
        })

        it('offers no retry on the stale warning of a rejected request', async () => {
            const wrapper = await render({
                error: new ApiError(400, { code: 'invalid_parameter', message: 'x' }),
                hasData: true,
            })
            expect(wrapper.find('[role="alert"]').exists()).toBe(true)
            expect(buttons(wrapper)).toHaveLength(0)
        })
    })
})
