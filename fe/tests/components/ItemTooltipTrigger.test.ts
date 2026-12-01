import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { RouterLink } from 'vue-router'

import { ApiError } from '@/api/errors'
import panelSource from '@/components/common/ItemTooltipPanel.vue?raw'
import ItemTooltipTrigger from '@/components/common/ItemTooltipTrigger.vue'
import source from '@/components/common/ItemTooltipTrigger.vue?raw'

import { itemTooltip, tooltipParts } from '../helpers/fixtures'
import { stubHover } from '../helpers/hover'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const PATH = '/api/v1/items/{item_id}/tooltip'
const SWORD = itemTooltip(7, { name: 'Thunderfury', quality: 'LEGENDARY', tooltip: tooltipParts({ slot: 'One-Hand' }) })

/** A trigger around an item link that binds the description the way the item name does. */
const Harness = defineComponent({
    props: { itemId: { type: Number, default: 7 } },
    setup(props) {
        return () =>
            h(
                ItemTooltipTrigger,
                { itemId: props.itemId, name: 'Thunderfury', quality: 'LEGENDARY' },
                {
                    default: ({ describedby }: { describedby: string | undefined }) =>
                        h(RouterLink, { to: '/health', 'aria-describedby': describedby }, () => 'Thunderfury'),
                },
            )
    },
})

const card = () => document.body.querySelector('[role="tooltip"]')

async function mountTrigger() {
    const result = await mountApp(Harness)
    return { ...result, link: result.wrapper.get('a'), trigger: result.wrapper.get('.tooltip-trigger') }
}

describe('ItemTooltipTrigger', () => {
    beforeEach(() => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        stubHover(true)
        get.mockReset()
        get.mockResolvedValue({ data: { data: SWORD } })
    })
    afterEach(() => {
        vi.useRealTimers()
        vi.unstubAllGlobals()
    })

    it('asks nothing and shows nothing before the card opens', async () => {
        await mountTrigger()
        await flushPromises()
        expect(get).not.toHaveBeenCalled()
        expect(card()).toBeNull()
    })

    it('opens after 250 ms of hover, requests the tooltip then and describes the link by the card', async () => {
        const { trigger, link } = await mountTrigger()
        await trigger.trigger('pointerenter')
        await vi.advanceTimersByTimeAsync(249)
        expect(card()).toBeNull()
        expect(get).not.toHaveBeenCalled()
        await vi.advanceTimersByTimeAsync(1)
        await flushPromises()
        expect(card()?.textContent).toContain('One-Hand')
        expect(get).toHaveBeenCalledWith(PATH, { params: { path: { item_id: 7 } } })
        expect(link.attributes('aria-describedby')).toBe(card()?.id)
        expect(card()?.id).not.toBe('')
    })

    it('opens at once on keyboard focus', async () => {
        const { link } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        expect(card()).not.toBeNull()
        expect(link.attributes('aria-describedby')).toBeDefined()
    })

    it('shows the name and a progress bar while the tooltip loads', async () => {
        get.mockReturnValue(new Promise(() => undefined))
        const { link } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        expect(card()?.textContent).toContain('Thunderfury')
        expect(card()?.querySelector('[role="progressbar"]')).not.toBeNull()
    })

    it('closes when the pointer leaves and drops the description', async () => {
        const { trigger, link } = await mountTrigger()
        await trigger.trigger('pointerenter')
        await vi.advanceTimersByTimeAsync(250)
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeDefined()
        await trigger.trigger('pointerleave')
        await vi.advanceTimersByTimeAsync(300)
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeUndefined()
    })

    it('closes on blur and drops the description', async () => {
        const { link } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeDefined()
        await link.trigger('focusout')
        await vi.advanceTimersByTimeAsync(300)
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeUndefined()
    })

    it('closes on Escape while only the pointer is over it', async () => {
        const { trigger, link } = await mountTrigger()
        await trigger.trigger('pointerenter')
        await vi.advanceTimersByTimeAsync(250)
        await flushPromises()
        expect(card()).not.toBeNull()
        document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeUndefined()
    })

    it('closes on Escape while the link has focus', async () => {
        const { link } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        await link.trigger('keydown', { key: 'Escape' })
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeUndefined()
    })

    it('stays open while the pointer is over the card', async () => {
        const { trigger, link } = await mountTrigger()
        await trigger.trigger('pointerenter')
        await vi.advanceTimersByTimeAsync(250)
        await flushPromises()
        await trigger.trigger('pointerleave')
        card()?.dispatchEvent(new Event('pointerenter'))
        await vi.advanceTimersByTimeAsync(1000)
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeDefined()
        card()?.dispatchEvent(new Event('pointerleave'))
        await vi.advanceTimersByTimeAsync(300)
        await flushPromises()
        expect(link.attributes('aria-describedby')).toBeUndefined()
    })

    it('requests the tooltip of an item once however often it opens', async () => {
        const { link } = await mountTrigger()
        for (let round = 0; round < 3; round += 1) {
            link.element.focus()
            await flushPromises()
            await link.trigger('focusout')
            await vi.advanceTimersByTimeAsync(300)
            await flushPromises()
        }
        expect(get).toHaveBeenCalledTimes(1)
    })

    it('does not take the click from the link', async () => {
        const { link, router } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        expect(card()).not.toBeNull()
        vi.useRealTimers()
        await link.trigger('click')
        await vi.waitFor(() => {
            expect(router.currentRoute.value.path).toBe('/health')
        })
    })

    it('does not open for the focus a mouse click gives', async () => {
        const { link } = await mountTrigger()
        vi.spyOn(link.element, 'matches').mockReturnValue(false)
        link.element.focus()
        await vi.advanceTimersByTimeAsync(1000)
        expect(card()).toBeNull()
        expect(get).not.toHaveBeenCalled()
    })

    it('does not open for a touch pointer', async () => {
        const { trigger } = await mountTrigger()
        await trigger.trigger('pointerenter', { pointerType: 'touch' })
        await vi.advanceTimersByTimeAsync(1000)
        expect(card()).toBeNull()
        expect(get).not.toHaveBeenCalled()
    })

    it('does not open on a device that cannot hover', async () => {
        stubHover(false)
        const { trigger, link } = await mountTrigger()
        await trigger.trigger('pointerenter')
        link.element.focus()
        await vi.advanceTimersByTimeAsync(1000)
        expect(card()).toBeNull()
        expect(get).not.toHaveBeenCalled()
    })

    it('creates no overlay before the first hover or focus, and keeps it afterwards', async () => {
        const { wrapper, link } = await mountTrigger()
        const overlay = () => wrapper.findComponent({ name: 'VOverlay' }).exists()
        expect(overlay()).toBe(false)
        link.element.focus()
        await flushPromises()
        expect(overlay()).toBe(true)
        await link.trigger('focusout')
        await vi.advanceTimersByTimeAsync(300)
        await flushPromises()
        expect(overlay()).toBe(true)
    })

    it('limits the card to the window height and scrolls inside it', () => {
        expect(source).toContain('--tooltip-viewport: 100vh')
        expect(source).toMatch(/@supports \(height: 100dvh\) \{[^}]*--tooltip-viewport: 100dvh/)
        expect(source).toContain('--tooltip-max-height: calc(var(--tooltip-viewport) - 24px)')
        expect(panelSource).toMatch(/max-height: var\(--tooltip-max-height/)
        expect(panelSource).toMatch(/overflow-y: auto/)
    })

    it('shows a short message for an unknown item, not the error alert', async () => {
        get.mockRejectedValue(new ApiError(404, { code: 'not_found', message: 'unknown item' }))
        const { link } = await mountTrigger()
        link.element.focus()
        await flushPromises()
        expect(card()?.textContent).toContain('Details could not be loaded.')
        expect(card()?.querySelector('.v-alert')).toBeNull()
    })
})
