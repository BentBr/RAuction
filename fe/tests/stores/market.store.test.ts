import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

import { useMarketStore } from '@/stores/market'

import { market } from '../helpers/fixtures'

describe('market store', () => {
    beforeEach(() => {
        setActivePinia(createPinia())
    })

    it('picks the first non-empty market when nothing is stored', () => {
        const store = useMarketStore()
        store.reconcile([market(1, { empty: true }), market(2), market(3)])
        expect(store.houseId).toBe(2)
    })

    it('keeps a stored id that still exists', () => {
        localStorage.setItem('rauction.houseId', '3')
        const store = useMarketStore()
        store.reconcile([market(2), market(3)])
        expect(store.houseId).toBe(3)
    })

    it('replaces a stored id that vanished', () => {
        localStorage.setItem('rauction.houseId', '9')
        const store = useMarketStore()
        store.reconcile([market(2), market(3)])
        expect(store.houseId).toBe(2)
        expect(localStorage.getItem('rauction.houseId')).toBe('2')
    })

    it('persists the selection', () => {
        const store = useMarketStore()
        store.setHouse(7)
        expect(store.houseId).toBe(7)
        expect(localStorage.getItem('rauction.houseId')).toBe('7')
    })

    it('has no selection when every market is empty', () => {
        const store = useMarketStore()
        store.reconcile([market(1, { empty: true })])
        expect(store.houseId).toBeNull()
    })

    it('ignores a junk stored value', () => {
        localStorage.setItem('rauction.houseId', 'abc')
        expect(useMarketStore().houseId).toBeNull()
    })
})
