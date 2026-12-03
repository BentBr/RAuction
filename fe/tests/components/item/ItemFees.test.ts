import type { VueWrapper } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import type { Faction, RulesetItemDetail } from '@/api/types'
import ItemFees from '@/components/item/ItemFees.vue'

import { factionDetail, rulesetItemDetail, saleFees } from '../../helpers/fixtures'
import { mountApp } from '../../helpers/mount'

/** Alliance lists at 1g, Horde lists nothing, Blackwater lists at 2g with its own rates. */
const ITEM = rulesetItemDetail(7, {
    alliance: factionDetail(10000),
    horde: factionDetail(null, undefined, { house_id: 113 }),
    neutral: factionDetail(20000, undefined, {
        house_id: 116,
        fees: saleFees(20000, { cut_bps: 1500, deposit_bps: 10000, deposit: 600 }),
    }),
})

async function mountFees(item: RulesetItemDetail, anyVariant = false): Promise<VueWrapper> {
    const { wrapper } = await mountApp(ItemFees, { props: { item, anyVariant } })
    return wrapper
}

function cellsOf(wrapper: VueWrapper, faction: Faction): string[] {
    return wrapper
        .get(`tr[data-fees="${faction}"]`)
        .findAll('td')
        .map((cell) => cell.text().replace(/\s+/g, ' '))
}

describe('ItemFees', () => {
    it('is a titled table with a column per figure', async () => {
        const wrapper = await mountFees(ITEM)
        expect(wrapper.get('.v-card-title').text()).toBe('Auction house fees')
        const headers = wrapper.findAll('thead th').map((cell) => cell.text())
        expect(headers).toEqual(['House', 'Lowest price', 'Cut', 'Seller receives', 'Deposit (returned when sold)'])
        // Every cell names its column, which a narrow screen shows before the value.
        expect(
            wrapper
                .get('tr[data-fees="alliance"]')
                .findAll('td')
                .map((cell) => cell.attributes('data-label')),
        ).toEqual(headers)
    })

    it('shows the lowest price, the cut with its rate, what the seller receives and the deposit', async () => {
        const wrapper = await mountFees(ITEM)
        expect(cellsOf(wrapper, 'alliance')).toEqual([
            'Alliance',
            '1g 0s 0c',
            '5s 0c (5 %)',
            '95s 0c',
            '1s 20c (20 % of the vendor price)',
        ])
    })

    it('keeps 15 % at Blackwater, with the full vendor price as deposit', async () => {
        const wrapper = await mountFees(ITEM)
        expect(cellsOf(wrapper, 'neutral')).toEqual([
            'Blackwater',
            '2g 0s 0c',
            '30s 0c (15 %)',
            '1g 70s 0c',
            '6s 0c (100 % of the vendor price)',
        ])
    })

    it('shows the rates and the deposit but no price figures for a faction that lists nothing', async () => {
        const wrapper = await mountFees(ITEM)
        expect(cellsOf(wrapper, 'horde')).toEqual(['Horde', '—', '— (5 %)', '—', '1s 20c (20 % of the vendor price)'])
    })

    it('shows a dash with the rate for the deposit while the vendor price is not known', async () => {
        const item = rulesetItemDetail(7, {
            alliance: factionDetail(10000, undefined, { fees: saleFees(10000, { deposit: null }) }),
        })
        const wrapper = await mountFees(item)
        expect(cellsOf(wrapper, 'alliance')[4]).toBe('— (20 % of the vendor price)')
        expect(cellsOf(wrapper, 'alliance')[3]).toBe('95s 0c')
    })

    it('says the rates are measured and which auction length the deposit assumes', async () => {
        const text = (await mountFees(ITEM)).get('.item-fees__footnote').text()
        expect(text).toContain('measured from player data, not published by Blizzard')
        expect(text).toContain('8 hour auction')
        expect(text).toContain('lost when the auction expires or is cancelled')
        expect(text).not.toContain('official')
    })

    it('says the prices are those of all variants only for an item with several variants', async () => {
        const note = 'cheapest of all variants'
        expect((await mountFees(ITEM)).text()).not.toContain(note)
        expect((await mountFees(ITEM, true)).text()).toContain(note)
    })
})
