import { describe, expect, it } from 'vitest'

import CoinAmount from '@/components/common/CoinAmount.vue'
import source from '@/components/common/CoinAmount.vue?raw'

import { mountApp } from '../helpers/mount'

async function amount(copper: number) {
    const { wrapper } = await mountApp(CoinAmount, { props: { copper } })
    return {
        wrapper,
        spoken: wrapper.get('.visually-hidden').text(),
        shown: wrapper.get('.coin-amount__visual').text(),
        coins: wrapper.findAll('.coin').map((coin) => coin.classes().find((name) => name.startsWith('coin--'))),
    }
}

describe('CoinAmount', () => {
    it('reads gold, silver and copper aloud and shows each amount before its coin', async () => {
        const { spoken, shown, coins } = await amount(116_533)
        expect(spoken).toBe('11 gold 65 silver 33 copper')
        expect(shown).toBe('11 65 33')
        expect(coins).toEqual(['coin--gold', 'coin--silver', 'coin--copper'])
    })

    it('leaves out the parts that are zero', async () => {
        expect((await amount(20_000)).spoken).toBe('2 gold')
        expect((await amount(5_009)).spoken).toBe('50 silver 9 copper')
        expect((await amount(100)).coins).toEqual(['coin--silver'])
    })

    it('shows zero as copper', async () => {
        const { spoken, coins } = await amount(0)
        expect(spoken).toBe('0 copper')
        expect(coins).toEqual(['coin--copper'])
    })

    it('hides the drawn coins from assistive technology', async () => {
        const { wrapper } = await amount(116_533)
        expect(wrapper.get('.coin-amount__visual').attributes('aria-hidden')).toBe('true')
    })

    it('draws each coin about 0.8em wide with a darker ring and a 2px gap to its number', () => {
        expect(source).toMatch(/\.coin \{[^}]*width: 0\.8em/)
        expect(source).toMatch(/\.coin \{[^}]*height: 0\.8em/)
        expect(source).toMatch(/\.coin \{[^}]*margin-left: 2px/)
        expect(source).toMatch(/\.coin \{[^}]*box-shadow: inset 0 0 0 1\.5px color-mix\(/)
    })

    it('takes its colours from the theme tokens', () => {
        expect(source).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
        expect(source).toContain('--v-theme-tooltip-coin-gold')
    })
})
