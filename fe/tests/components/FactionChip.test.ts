import { describe, expect, it } from 'vitest'

import FactionChip from '@/components/common/FactionChip.vue'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'

import { mountApp } from '../helpers/mount'
import { useComposable } from '../helpers/setup-composable'

describe('FactionChip', () => {
    it.each([
        ['alliance', 'Alliance', 'Stormwind, Ironforge, Darnassus'],
        ['horde', 'Horde', 'Orgrimmar, Undercity, Thunder Bluff'],
        ['neutral', 'Blackwater', 'Booty Bay, Gadgetzan, Everlook'],
    ] as const)('shows %s with its cities as accessible label', async (faction, name, cities) => {
        const { wrapper } = await mountApp(FactionChip, { props: { faction } })
        expect(wrapper.text()).toBe(name)
        expect(wrapper.get('.v-chip').attributes('aria-label')).toBe(`${name}: ${cities}`)
    })

    it('colours the chip with the faction token', async () => {
        const { wrapper } = await mountApp(FactionChip, { props: { faction: 'horde' } })
        expect(wrapper.get('.v-chip').classes()).toContain('text-faction-horde')
    })
})

describe('useFactionLabel', () => {
    it('names every faction and its cities', async () => {
        const { result } = await useComposable(useFactionLabel)
        expect(FACTIONS.map((faction) => result.name(faction))).toEqual(['Alliance', 'Horde', 'Blackwater'])
        expect(result.cities('neutral')).toBe('Booty Bay, Gadgetzan, Everlook')
    })
})
