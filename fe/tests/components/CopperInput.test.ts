import { defineComponent, h, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import CopperInput from '@/components/common/CopperInput.vue'

import { mountApp } from '../helpers/mount'

async function mountInput(modelValue: number | null, errorMessages: string[] = []) {
    const { wrapper } = await mountApp(CopperInput, { props: { modelValue, label: 'Minimum price', errorMessages } })
    const inputs = wrapper.findAll('input')
    return { wrapper, inputs }
}

type Mounted = Awaited<ReturnType<typeof mountInput>>

function emitted(wrapper: Mounted['wrapper']): (number | null)[] {
    return (wrapper.emitted('update:modelValue') ?? []).map(([value]) => value as number | null)
}

const settle = async (): Promise<void> => {
    await vi.advanceTimersByTimeAsync(300)
}

describe('CopperInput', () => {
    beforeEach(() => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    })
    afterEach(() => {
        vi.useRealTimers()
    })

    it('shows an amount as gold, silver and copper', async () => {
        const { inputs } = await mountInput(123456)
        expect(inputs.map((input) => input.element.value)).toEqual(['12', '34', '56'])
    })

    it('keeps units that are zero empty', async () => {
        expect((await mountInput(150)).inputs.map((input) => input.element.value)).toEqual(['', '1', '50'])
        expect((await mountInput(20000)).inputs.map((input) => input.element.value)).toEqual(['2', '', ''])
        expect((await mountInput(0)).inputs.map((input) => input.element.value)).toEqual(['', '', '0'])
    })

    it('shows empty fields for no amount', async () => {
        const { inputs } = await mountInput(null)
        expect(inputs.map((input) => input.element.value)).toEqual(['', '', ''])
    })

    it('reports copper only after the user stopped typing, counting an empty unit as zero', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[0]?.setValue('2')
        await inputs[2]?.setValue('5')
        await vi.advanceTimersByTimeAsync(299)
        expect(emitted(wrapper)).toEqual([])
        await vi.advanceTimersByTimeAsync(2)
        expect(emitted(wrapper)).toEqual([20005])
    })

    it('reports null when the last filled field is emptied', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('5')
        await settle()
        await wrapper.setProps({ modelValue: 500 })
        await inputs[1]?.setValue('')
        await settle()
        expect(emitted(wrapper)).toEqual([500, null])
    })

    it.each(['1.5', '1,5', 'x'])('rejects the text "%s" with an error and does not report it', async (text) => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[0]?.setValue(text)
        await settle()
        expect(inputs[0]?.element.value).toBe(text)
        expect(wrapper.text()).toContain('Enter whole numbers only.')
        expect(emitted(wrapper)).toEqual([])
    })

    it('clears the error and reports once the text is a whole number', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[0]?.setValue('1.5')
        await inputs[0]?.setValue('15')
        await settle()
        expect(wrapper.text()).not.toContain('Enter whole numbers only.')
        expect(emitted(wrapper)).toEqual([150000])
    })

    it('limits silver and copper to two digits and gold to eleven', async () => {
        const { inputs } = await mountInput(null)
        expect(inputs.map((input) => input.attributes('maxlength'))).toEqual(['11', '2', '2'])
    })

    it('shows the largest amount the URL accepts without cutting it', async () => {
        const { inputs } = await mountInput(999999999999999)
        expect(inputs.map((input) => input.element.value)).toEqual(['99999999999', '99', '99'])
    })

    it('shows outside errors', async () => {
        const { wrapper } = await mountInput(null, ['The minimum price is above the maximum price.'])
        expect(wrapper.text()).toContain('The minimum price is above the maximum price.')
    })

    it('shows a changed outside value but not the echo of its own', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('150')
        await settle()
        await wrapper.setProps({ modelValue: 15000 })
        expect(inputs.map((input) => input.element.value)).toEqual(['', '150', ''])
        await wrapper.setProps({ modelValue: null })
        expect(inputs.map((input) => input.element.value)).toEqual(['', '', ''])
    })

    it('labels each field with the unit', async () => {
        const { wrapper } = await mountInput(null)
        expect(wrapper.findAll('input').map((input) => input.attributes('aria-label'))).toEqual([
            'Minimum price: gold',
            'Minimum price: silver',
            'Minimum price: copper',
        ])
    })

    it('reports a pending amount at once when focus leaves the fields', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[2]?.setValue('5')
        await inputs[2]?.trigger('focusout', { relatedTarget: inputs[1]?.element })
        expect(emitted(wrapper)).toEqual([])
        await inputs[2]?.trigger('focusout', { relatedTarget: null })
        expect(emitted(wrapper)).toEqual([5])
    })

    it('reports a pending amount at once on Enter', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[0]?.setValue('1')
        await inputs[0]?.trigger('keydown', { key: 'Enter' })
        expect(emitted(wrapper)).toEqual([10000])
    })

    it('reports a pending amount when it is removed from the page', async () => {
        const onUpdate = vi.fn()
        const shown = ref(true)
        const host = defineComponent({
            render: () =>
                shown.value
                    ? h(CopperInput, { modelValue: null, label: 'Minimum price', 'onUpdate:modelValue': onUpdate })
                    : null,
        })
        const { wrapper } = await mountApp(host)
        await wrapper.findAll('input')[1]?.setValue('2')
        shown.value = false
        await nextTick()
        expect(onUpdate).toHaveBeenCalledWith(200)
    })

    it('does not report an amount equal to the current one', async () => {
        const { wrapper, inputs } = await mountInput(500)
        await inputs[2]?.setValue('0')
        await inputs[1]?.setValue('5')
        await settle()
        expect(emitted(wrapper)).toEqual([])
    })

    it('drops a pending amount when the outside value changes', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('9')
        await wrapper.setProps({ modelValue: 20000 })
        await settle()
        expect(emitted(wrapper)).toEqual([])
        expect(inputs.map((input) => input.element.value)).toEqual(['2', '', ''])
    })

    it('resyncs on an outside change to an amount it reported that was never echoed', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('1')
        await settle()
        expect(emitted(wrapper)).toEqual([100])
        await vi.advanceTimersByTimeAsync(5000)
        await inputs[1]?.setValue('15')
        await wrapper.setProps({ modelValue: 100 })
        expect(inputs.map((input) => input.element.value)).toEqual(['', '1', ''])
    })

    it('keeps what is typed after a commit when the echo of that commit arrives', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('1')
        await settle()
        await inputs[1]?.setValue('15')
        await wrapper.setProps({ modelValue: 100 })
        expect(inputs[1]?.element.value).toBe('15')
        await settle()
        expect(emitted(wrapper)).toEqual([100, 1500])
    })

    describe('accessibility', () => {
        it('is a group named like the field', async () => {
            const { wrapper } = await mountInput(null)
            const group = wrapper.get('[role="group"]')
            expect(group.attributes('aria-label')).toBe('Minimum price')
        })

        it('prefers the explicit accessible name for the group', async () => {
            const { wrapper } = await mountApp(CopperInput, {
                props: { modelValue: null, label: 'From', ariaLabel: 'Price from' },
            })
            expect(wrapper.get('[role="group"]').attributes('aria-label')).toBe('Price from')
        })

        it('points the visible label at the first field', async () => {
            const { wrapper, inputs } = await mountInput(null)
            const label = wrapper.get('label.v-label')
            const target = label.attributes('for')
            expect(target).toBeTruthy()
            expect(inputs[0]?.attributes('id')).toBe(target)
            expect(inputs[1]?.attributes('id')).not.toBe(target)
        })

        it('has no error wiring while the amount is fine', async () => {
            const { inputs } = await mountInput(500)
            for (const input of inputs) {
                expect(input.attributes('aria-invalid')).toBeUndefined()
                expect(input.attributes('aria-describedby')).toBeUndefined()
            }
        })

        it('ties an outside error to every field of the amount', async () => {
            const { wrapper, inputs } = await mountInput(500, ['The minimum price is above the maximum price.'])
            for (const input of inputs) {
                expect(input.attributes('aria-invalid')).toBe('true')
                const id = input.attributes('aria-describedby')
                expect(id).toBeTruthy()
                expect(wrapper.get(`#${id ?? ''}`).text()).toContain('above the maximum price')
            }
        })

        it('ties the whole-number error to the fields as well', async () => {
            const { wrapper, inputs } = await mountInput(null)
            await inputs[0]?.setValue('1.5')
            const id = inputs[0]?.attributes('aria-describedby')
            expect(inputs[0]?.attributes('aria-invalid')).toBe('true')
            expect(wrapper.get(`#${id ?? ''}`).text()).toContain('whole')
        })
    })
})
