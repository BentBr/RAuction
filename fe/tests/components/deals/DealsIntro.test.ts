import { describe, expect, it } from 'vitest'

import DealsIntro from '@/components/deals/DealsIntro.vue'

import { mountApp } from '../../helpers/mount'

const KEY = 'rauction.dealsIntroDismissed'

describe('DealsIntro', () => {
    it('says what the tool is in a heading and four points', async () => {
        const { wrapper } = await mountApp(DealsIntro)
        expect(wrapper.get('h2').text()).toBe('Welcome to RAuction')
        expect(wrapper.findAll('li').map((item) => item.text())).toEqual([
            'Hourly scans of every auction house of the chosen ruleset.',
            'The lowest prices of Alliance, Horde and Blackwater side by side.',
            'Price history and estimated sales for every item.',
            'Suggested buys where a listing is well below the usual price.',
        ])
    })

    it('hides itself when dismissed and remembers that', async () => {
        const { wrapper } = await mountApp(DealsIntro)
        await wrapper.get('button[aria-label="Dismiss"]').trigger('click')
        expect(wrapper.find('.deals-intro').exists()).toBe(false)
        expect(localStorage.getItem(KEY)).toBe('true')
        expect(wrapper.emitted('dismissed')).toHaveLength(1)
    })

    it('stays hidden once it was dismissed', async () => {
        localStorage.setItem(KEY, 'true')
        const { wrapper } = await mountApp(DealsIntro)
        expect(wrapper.find('.deals-intro').exists()).toBe(false)
    })
})
