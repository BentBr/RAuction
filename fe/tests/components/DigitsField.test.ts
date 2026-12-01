import { defineComponent, h, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import DigitsField from '@/components/common/DigitsField.vue'

import { mountApp } from '../helpers/mount'

async function mountField(modelValue = '', props: Record<string, unknown> = {}) {
    const { wrapper } = await mountApp(DigitsField, { props: { modelValue, maxLength: 3, ...props } })
    return { wrapper, input: wrapper.get('input') }
}

const emitted = (wrapper: Awaited<ReturnType<typeof mountField>>['wrapper']): string[] =>
    (wrapper.emitted('update:modelValue') ?? []).map(([value]) => value as string)

describe('DigitsField', () => {
    beforeEach(() => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('reports the digits after the user stopped typing', async () => {
        const { wrapper, input } = await mountField()
        await input.setValue('12a')
        await vi.advanceTimersByTimeAsync(299)
        expect(emitted(wrapper)).toEqual([])
        await vi.advanceTimersByTimeAsync(1)
        expect(emitted(wrapper)).toEqual(['12'])
    })

    it('reports a pending value at once on blur', async () => {
        const { wrapper, input } = await mountField()
        await input.setValue('7')
        await input.trigger('blur')
        expect(emitted(wrapper)).toEqual(['7'])
    })

    it('reports a pending value at once on Enter', async () => {
        const { wrapper, input } = await mountField()
        await input.setValue('8')
        await input.trigger('keydown', { key: 'Enter' })
        expect(emitted(wrapper)).toEqual(['8'])
    })

    it('reports a pending value when it is removed from the page', async () => {
        const onUpdate = vi.fn()
        const shown = ref(true)
        const host = defineComponent({
            render: () =>
                shown.value ? h(DigitsField, { modelValue: '', maxLength: 3, 'onUpdate:modelValue': onUpdate }) : null,
        })
        const { wrapper } = await mountApp(host)
        await wrapper.get('input').setValue('9')
        shown.value = false
        await nextTick()
        expect(onUpdate).toHaveBeenCalledWith('9')
    })

    it('does not report a value equal to the current one', async () => {
        const { wrapper, input } = await mountField('5')
        await input.setValue('5')
        await input.trigger('blur')
        await vi.advanceTimersByTimeAsync(1000)
        expect(emitted(wrapper)).toEqual([])
    })

    it('shows the clamped number when the typed one is above the maximum', async () => {
        const { wrapper, input } = await mountField('', { max: 100 })
        await input.setValue('500')
        expect(input.element.value).toBe('100')
        await vi.advanceTimersByTimeAsync(300)
        expect(emitted(wrapper)).toEqual(['100'])
    })

    it('shows the clamped number also when the URL already holds the maximum', async () => {
        const { wrapper, input } = await mountField('100', { max: 100 })
        await input.setValue('500')
        expect(input.element.value).toBe('100')
        await vi.advanceTimersByTimeAsync(300)
        expect(emitted(wrapper)).toEqual([])
    })
})
