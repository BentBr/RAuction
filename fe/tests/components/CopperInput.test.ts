import { describe, expect, it } from 'vitest'

import CopperInput from '@/components/common/CopperInput.vue'

import { mountApp } from '../helpers/mount'

async function mountInput(modelValue: number | null) {
    const { wrapper } = await mountApp(CopperInput, { props: { modelValue, label: 'Minimum price' } })
    const inputs = wrapper.findAll('input')
    return { wrapper, inputs }
}

function emitted(wrapper: Awaited<ReturnType<typeof mountInput>>['wrapper']): (number | null)[] {
    return (wrapper.emitted('update:modelValue') ?? []).map(([value]) => value as number | null)
}

describe('CopperInput', () => {
    it('shows an amount as gold, silver and copper', async () => {
        const { inputs } = await mountInput(123456)
        expect(inputs.map((input) => input.element.value)).toEqual(['12', '34', '56'])
    })

    it('shows empty fields for no amount', async () => {
        const { inputs } = await mountInput(null)
        expect(inputs.map((input) => input.element.value)).toEqual(['', '', ''])
    })

    it('emits copper, counting an empty unit as zero', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[0]?.setValue('2')
        await inputs[2]?.setValue('5')
        expect(emitted(wrapper)).toEqual([20000, 20005])
    })

    it('emits null when the last filled field is emptied', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('5')
        await inputs[1]?.setValue('')
        expect(emitted(wrapper)).toEqual([500, null])
    })

    it('keeps digits only and carries over silver beyond 99', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('1x5-0')
        expect(inputs[1]?.element.value).toBe('150')
        expect(emitted(wrapper)).toEqual([15000])
    })

    it('shows a changed outside value but not the echo of its own', async () => {
        const { wrapper, inputs } = await mountInput(null)
        await inputs[1]?.setValue('150')
        await wrapper.setProps({ modelValue: 15000 })
        expect(inputs[1]?.element.value).toBe('150')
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
})
