import { describe, expect, it } from 'vitest'

import LowestPrice from '@/components/items/LowestPrice.vue'

import { moneyText, PRICE_COLUMN_CH } from '@/utils/money'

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

    it('gives every cell the same fixed price column, whatever the price', async () => {
        const long = await mountApp(LowestPrice, { props: { copper: 12_345_678, factions: ['alliance'] } })
        const short = await mountApp(LowestPrice, { props: { copper: 45, factions: ['horde', 'neutral'] } })
        const columns = (wrapper: typeof long.wrapper) => wrapper.get('.lowest-price').attributes('style')
        expect(columns(long.wrapper)).toContain(`${String(PRICE_COLUMN_CH)}ch`)
        expect(columns(long.wrapper)).toBe(columns(short.wrapper))
    })

    it('has a price column wide enough for six-digit gold', () => {
        const suffix = { gold: 'g', silver: 's', copper: 'c' }
        expect(moneyText(999_999_9999, suffix).length).toBeLessThanOrEqual(PRICE_COLUMN_CH)
        expect(moneyText(9_999_999_999, suffix)).toBe('999999g 99s 99c')
    })
})
