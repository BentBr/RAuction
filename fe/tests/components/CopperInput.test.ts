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
})
