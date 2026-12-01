import { describe, expect, it } from 'vitest'

import { useDealFilters } from '@/composables/useDealFilters'
import { useFactionFilter } from '@/composables/useFactionFilter'
import { useHistoryRange } from '@/composables/useHistoryRange'
import { useItemVariant } from '@/composables/useItemVariant'
import { usePagination } from '@/composables/usePagination'

import { rulesetMarket } from '../helpers/fixtures'
import { useComposable } from '../helpers/setup-composable'

const markets = [rulesetMarket('alliance'), rulesetMarket('horde'), rulesetMarket('neutral')]

/** Every URL writer once, as the components of one page hold them: each has its own composable instance. */
function writers() {
    return {
        paging: usePagination(),
        faction: useFactionFilter(() => markets),
        range: useHistoryRange(),
        variant: useItemVariant(['', 'b:5'], ''),
        deals: useDealFilters(),
    }
}

describe('URL writes from several components of one page', () => {
    it('keeps every change when they are made in the same moment', async () => {
        const { result, router } = await useComposable(writers, '/items/1?page=3')
        await Promise.all([
            result.paging.setSize(25),
            result.faction.setFaction('horde'),
            result.range.setRange('month'),
            result.variant.setVariant('b:5'),
            result.deals.setField('minDiscount', '30'),
        ])
        expect(router.currentRoute.value.query).toEqual({
            size: '25',
            faction: 'horde',
            range: 'month',
            variant: 'b:5',
            min_discount: '30',
        })
    })

    it('lets a later change build on a pending one', async () => {
        const { result, router } = await useComposable(writers, '/items/1')
        const first = result.paging.setSize(100)
        const second = result.faction.setFaction('neutral')
        await Promise.all([first, second])
        expect(router.currentRoute.value.query).toEqual({ size: '100', faction: 'neutral' })
    })
})

describe('URL writes after the route changed', () => {
    it('drops a write made for a route that is no longer current', async () => {
        const { result, router } = await useComposable(writers, '/items')
        await router.push('/scans?page=2')
        await result.paging.setSize(25)
        await result.faction.setFaction('horde')
        expect(router.currentRoute.value.fullPath).toBe('/scans?page=2')
    })

    it('still writes while the route is the one it was made on', async () => {
        const { result, router } = await useComposable(writers, '/items')
        await router.replace({ query: { search: 'x' } })
        await result.paging.setSize(25)
        expect(router.currentRoute.value.query).toEqual({ search: 'x', size: '25' })
    })
})
