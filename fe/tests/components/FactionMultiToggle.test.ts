import { describe, expect, it } from 'vitest'

import FactionMultiToggle from '@/components/common/FactionMultiToggle.vue'

import { mountApp } from '../helpers/mount'

async function mountToggle(selected: ('alliance' | 'horde' | 'neutral')[]) {
    const { wrapper } = await mountApp(FactionMultiToggle, { props: { modelValue: selected, label: 'Houses' } })
    return wrapper
}

describe('FactionMultiToggle', () => {
    it('is a labelled group of three toggle buttons named after the houses', async () => {
        const wrapper = await mountToggle(['alliance', 'horde', 'neutral'])
        expect(wrapper.get('[role="group"]').attributes('aria-label')).toBe('Houses')
        const buttons = wrapper.findAll('button')
        expect(buttons.map((button) => button.text())).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(buttons.map((button) => button.attributes('aria-pressed'))).toEqual(['true', 'true', 'true'])
    })

    it('shows which houses are selected', async () => {
        const wrapper = await mountToggle(['horde'])
        expect(wrapper.findAll('button').map((button) => button.attributes('aria-pressed'))).toEqual([
            'false',
            'true',
            'false',
        ])
    })

    it('emits the new selection in the fixed order when a house is toggled on or off', async () => {
        const wrapper = await mountToggle(['horde'])
        const [alliance, , neutral] = wrapper.findAll('button')
        await neutral?.trigger('click')
        expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([['horde', 'neutral']])
        await alliance?.trigger('click')
        expect(wrapper.emitted('update:modelValue')?.[1]).toEqual([['alliance', 'horde']])
    })

    it('keeps the last selected house: clicking it emits nothing and it is marked aria-disabled', async () => {
        const wrapper = await mountToggle(['horde'])
        const horde = wrapper.findAll('button')[1]
        expect(horde?.attributes('aria-disabled')).toBe('true')
        await horde?.trigger('click')
        expect(wrapper.emitted('update:modelValue')).toBeUndefined()
        expect(wrapper.findAll('button')[0]?.attributes('aria-disabled')).toBeUndefined()
    })
})
