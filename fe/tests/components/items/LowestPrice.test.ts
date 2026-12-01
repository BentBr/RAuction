import { describe, expect, it } from 'vitest'

import LowestPrice from '@/components/items/LowestPrice.vue'

import { mountApp } from '../../helpers/mount'

describe('LowestPrice', () => {
    it('shows the price and the faction badges in separate parts', async () => {
        const { wrapper } = await mountApp(LowestPrice, { props: { copper: 123456, factions: ['alliance', 'horde'] } })
        const price = wrapper.get('.lowest-price__price')
        const badges = wrapper.get('.lowest-price__badges')
        expect(price.text()).toBe('12g 34s 56c')
        expect(badges.text()).toContain('Alliance')
        expect(badges.text()).toContain('Horde')
        expect(price.element.contains(badges.element)).toBe(false)
        expect(badges.element.contains(price.element)).toBe(false)
    })

    it('shows a dash and no badge when nothing is listed', async () => {
        const { wrapper } = await mountApp(LowestPrice, { props: { copper: null, factions: [] } })
        expect(wrapper.get('.lowest-price__price').text()).toBe('—')
        expect(wrapper.find('.lowest-price__badges').exists()).toBe(false)
    })
})
