<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useListings } from '@/api/hooks/listings'
import type { Faction } from '@/api/types'
import FactionToggle from '@/components/common/FactionToggle.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import QueryState from '@/components/common/QueryState.vue'
import TimeText from '@/components/common/TimeText.vue'
import { useEnumLabel } from '@/composables/useEnumLabel'
import { useFactionFilter } from '@/composables/useFactionFilter'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { formatCount } from '@/utils/number'

/** The active listings of the chosen faction's house for one variant, cheapest first. The default faction is the cheapest one. */
const props = defineProps<{
    itemId: number
    variant: string
    /** Houses that exist, with whether the item is not listed there. */
    houses: { faction: Faction; houseId: number; empty: boolean }[]
    cheapest: Faction | null
}>()
const { t } = useI18n()
const label = useEnumLabel()
const { faction, available, setFaction } = useFactionFilter(
    () => props.houses,
    () => props.cheapest,
)
const { page, size, setPage, setSize } = usePagination()

const houseId = computed(() => props.houses.find((house) => house.faction === faction.value)?.houseId ?? null)
const listings = useListings(
    houseId,
    () => props.itemId,
    () => props.variant,
    page,
    size,
)
const { data } = listings

const headers = computed(() => [
    { key: 'unit_price', title: t('item.listings.unitPrice'), sortable: false },
    { key: 'quantity', title: t('item.listings.quantity'), sortable: false, align: 'end' as const },
    { key: 'bid', title: t('item.listings.bid'), sortable: false },
    { key: 'time_left', title: t('item.listings.timeLeft'), sortable: false },
    { key: 'first_seen_at', title: t('item.listings.firstSeen'), sortable: false },
])
</script>

<template>
    <section :aria-label="t('item.listings.title')">
        <h2 class="text-subtitle-1 mb-2">{{ t('item.listings.title') }}</h2>
        <FactionToggle
            :faction="faction"
            :available="available"
            :label="t('item.listings.faction')"
            class="mb-3"
            @choose="setFaction"
        />
        <QueryState
            :error="listings.error.value"
            :pending="listings.isPending.value && houseId !== null"
            :fetching="listings.isFetching.value"
            :has-data="data !== undefined"
            :empty="data?.items.length === 0 && data.meta.total === 0"
            :empty-text="t('item.listings.empty')"
            @retry="listings.refetch()"
        >
            <v-data-table-server
                :headers="headers"
                :items="data?.items ?? []"
                :items-length="data?.meta.total ?? 0"
                :page="page"
                :items-per-page="size"
                :items-per-page-options="[...PAGE_SIZES]"
                :no-data-text="t('item.listings.empty')"
                mobile-breakpoint="md"
                @update:page="setPage"
                @update:items-per-page="setSize"
            >
                <template #item.unit_price="{ item }"><MoneyText :copper="item.unit_price" /></template>
                <template #item.quantity="{ item }">
                    <span class="tabular">{{ formatCount(item.quantity) }}</span>
                </template>
                <template #item.bid="{ item }">
                    <span v-if="item.bid === null" class="text-medium-emphasis">—</span>
                    <MoneyText v-else :copper="item.bid" />
                </template>
                <template #item.time_left="{ item }">{{ label('item.listings.timeLefts', item.time_left) }}</template>
                <template #item.first_seen_at="{ item }"><TimeText :iso="item.first_seen_at" /></template>
            </v-data-table-server>
        </QueryState>
    </section>
</template>
