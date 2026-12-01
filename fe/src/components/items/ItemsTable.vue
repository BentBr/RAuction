<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Faction, RulesetItem, RulesetSortColumn } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { useItemFilters } from '@/composables/useItemFilters'
import { FACTIONS } from '@/utils/faction'
import { cheapestFactions, isEmphasised, totalQuantity, totalSoldPerDay } from '@/utils/itemFigures'
import { SORT_COLUMNS } from '@/utils/itemFilters'
import { formatCount } from '@/utils/number'

import FactionPriceCell from './FactionPriceCell.vue'
import ItemName from './ItemName.vue'
import SortHeader from './SortHeader.vue'

defineProps<{ items: RulesetItem[]; total: number }>()

interface SortItem {
    key: string
    order?: boolean | 'asc' | 'desc'
}

const { t } = useI18n()
const factionLabel = useFactionLabel()
const { filters, update } = useItemFilters()
const { page, size, setPage, setSize } = usePagination()

const FACTION_SORT: Record<Faction, RulesetSortColumn> = {
    alliance: 'price_alliance',
    horde: 'price_horde',
    neutral: 'price_neutral',
}

const headers = computed(() => [
    { key: 'name', title: t('items.columns.item'), sortable: true },
    ...FACTIONS.map((faction) => ({
        key: FACTION_SORT[faction],
        title: factionLabel.name(faction),
        sortable: true,
    })),
    { key: 'price', title: t('items.columns.lowest'), sortable: true },
    { key: 'spread', title: t('items.columns.spread'), sortable: true, align: 'end' as const },
    { key: 'quantity', title: t('items.columns.listed'), sortable: true, align: 'end' as const },
    { key: 'sold_per_day', title: t('items.columns.sold'), sortable: true, align: 'end' as const },
])

/** Header hints that explain a column; the faction columns name their cities. */
const hints = computed<Record<string, string>>(() => ({
    ...Object.fromEntries(FACTIONS.map((faction) => [FACTION_SORT[faction], factionLabel.cities(faction)])),
    spread: t('items.spreadHint'),
    sold_per_day: t('items.soldHint'),
}))
const hintedKeys = computed(() => Object.keys(hints.value))

const sortBy = computed<SortItem[]>(() =>
    filters.value.sort === null ? [] : [{ key: filters.value.sort, order: filters.value.desc ? 'desc' : 'asc' }],
)

function orderOf(current: readonly SortItem[], key: string | null | undefined): 'asc' | 'desc' | undefined {
    const order = current.find((item) => item.key === key)?.order
    return order === 'asc' || order === 'desc' ? order : undefined
}

function sortColumn(key: string): RulesetSortColumn | null {
    return SORT_COLUMNS.find((column) => column === key) ?? null
}

function changeSort(next: SortItem[]): void {
    const first = next[0]
    const sort = first === undefined ? null : sortColumn(first.key)
    void update({ sort, desc: sort !== null && first?.order === 'desc' })
}
</script>

<template>
    <v-data-table-server
        class="items-table"
        :headers="headers"
        :items="items"
        :items-length="total"
        :page="page"
        :items-per-page="size"
        :items-per-page-options="[...PAGE_SIZES]"
        :sort-by="sortBy"
        :no-data-text="t('common.noRowsOnPage')"
        mobile-breakpoint="md"
        item-value="item_id"
        @update:page="setPage"
        @update:items-per-page="setSize"
        @update:sort-by="changeSort"
    >
        <template v-for="key in hintedKeys" :key="key" #[`header.${key}`]="{ column, sortBy: current, toggleSort }">
            <SortHeader
                :title="column.title ?? ''"
                :hint="hints[key]"
                :order="orderOf(current, column.key)"
                @toggle="toggleSort(column)"
            />
        </template>
        <template #item.name="{ item }">
            <ItemName :item-id="item.item_id" :name="item.name" :quality="item.quality" :icon-url="item.icon_url" />
        </template>
        <template v-for="faction in FACTIONS" :key="faction" #[`item.${FACTION_SORT[faction]}`]="{ item }">
            <FactionPriceCell :figures="item[faction]" :emphasised="isEmphasised(item, faction)" />
        </template>
        <template #item.price="{ item }">
            <div class="d-flex align-center ga-2 flex-wrap justify-end justify-md-start">
                <span v-if="item.lowest_price === null" class="text-medium-emphasis">—</span>
                <template v-else>
                    <MoneyText :copper="item.lowest_price" />
                    <FactionChip
                        v-for="faction in cheapestFactions(item)"
                        :key="faction"
                        :faction="faction"
                        size="small"
                    />
                </template>
            </div>
        </template>
        <template #item.spread="{ item }">
            <span v-if="item.spread === null" class="text-medium-emphasis">—</span>
            <MoneyText v-else :copper="item.spread" />
        </template>
        <template #item.quantity="{ item }">
            <span class="tabular">{{ formatCount(totalQuantity(item)) }}</span>
        </template>
        <template #item.sold_per_day="{ item }">
            <span class="tabular">{{ formatCount(totalSoldPerDay(item)) }}</span>
            <span class="visually-hidden">{{ t('items.estimated') }}</span>
        </template>
    </v-data-table-server>
</template>
