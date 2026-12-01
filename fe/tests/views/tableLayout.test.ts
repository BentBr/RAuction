import { beforeEach, describe, expect, it, vi } from 'vitest'

import { ITEM_COLUMN_MIN_WIDTH } from '@/utils/tableLayout'

import { rulesetDeal, rulesetItem } from '../helpers/fixtures'
import { dealsBody, mountDealsPage } from '../helpers/dealsPage'
import { mountItemsPage, respondItems } from '../helpers/itemsList'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

describe('the Item column', () => {
    beforeEach(() => {
        get.mockReset()
    })

    it('has a minimum width in the item list, so the table scrolls inside its container instead', async () => {
        respondItems(get, [rulesetItem(1, { alliance: 100 }, { name: 'A very long item name of the realm' })])
        const { wrapper } = await mountItemsPage()
        const header = wrapper.findAll('thead th')[0]
        expect(header?.text()).toContain('Item')
        expect(header?.attributes('style')).toContain(`min-width: ${ITEM_COLUMN_MIN_WIDTH}`)
        expect(wrapper.find('.v-table__wrapper').exists()).toBe(true)
    })

    it('has a minimum width in the suggested buys too', async () => {
        get.mockResolvedValue({ data: dealsBody([rulesetDeal(1)]) })
        const { wrapper } = await mountDealsPage()
        expect(wrapper.findAll('thead th')[0]?.attributes('style')).toContain(`min-width: ${ITEM_COLUMN_MIN_WIDTH}`)
    })
})
