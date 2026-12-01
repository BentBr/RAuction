import { describe, expect, it } from 'vitest'

import FactionCards from '@/components/item/FactionCards.vue'

import { factionDetail, rulesetItemDetail } from '../../helpers/fixtures'
import { mountApp } from '../../helpers/mount'

const cardOf = (quantity: number) => rulesetItemDetail(1, { alliance: factionDetail(500, undefined, { quantity }) })

describe('FactionCards units listed', () => {
    it.each([
        [0, '0 units listed'],
        [1, '1 unit listed'],
        [2, '2 units listed'],
        [1234, '1,234 units listed'],
    ])('reads %i as "%s"', async (quantity, text) => {
        const { wrapper } = await mountApp(FactionCards, { props: { item: cardOf(quantity) } })
        expect(wrapper.get('[data-faction="alliance"]').text()).toContain(text)
    })
})
