import { defineStore } from 'pinia'
import { ref } from 'vue'

import type { Market } from '@/api/types'
import { readStorage, writeStorage } from '@/utils/safeStorage'

const STORAGE_KEY = 'rauction.houseId'

function readStoredHouse(): number | null {
    const raw = readStorage(STORAGE_KEY)
    return raw !== null && /^\d+$/.test(raw) ? Number(raw) : null
}

/** The selected market (auction house), kept across visits. Server data stays in the query cache. */
export const useMarketStore = defineStore('market', () => {
    const houseId = ref<number | null>(readStoredHouse())

    function setHouse(id: number): void {
        houseId.value = id
        writeStorage(STORAGE_KEY, String(id))
    }

    /** Keep the selection when its market is still listed, otherwise fall back to the first non-empty one. */
    function reconcile(markets: readonly Market[]): void {
        const visible = markets.filter((market) => !market.empty)
        if (visible.some((market) => market.house_id === houseId.value)) return
        const first = visible[0]
        if (first === undefined) {
            houseId.value = null
            return
        }
        setHouse(first.house_id)
    }

    return { houseId, setHouse, reconcile }
})
