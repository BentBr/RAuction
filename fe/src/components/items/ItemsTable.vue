<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { RulesetItem, RulesetSortColumn } from '@/api/types'
import MoneyText from '@/components/common/MoneyText.vue'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { useItemFilters } from '@/composables/useItemFilters'
import { cheapestFactions, isEmphasised, totalQuantity, totalSoldPerDay } from '@/utils/itemFigures'
import { FACTION_SORT, SORT_COLUMNS } from '@/utils/itemFilters'
import { formatCount } from '@/utils/number'
import { ITEM_COLUMN_MIN_WIDTH } from '@/utils/tableLayout'

import FactionPriceCell from './FactionPriceCell.vue'
import ItemName from './ItemName.vue'
import LowestPrice from './LowestPrice.vue'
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

/** The houses that count; with only one, comparing them (spread, cheapest at) means nothing. */
const factions = computed(() => filters.value.factions)
const comparing = computed(() => factions.value.length > 1)
/** With one house selected the item page opens on that house. */
const single = computed(() => (factions.value.length === 1 ? factions.value[0] : undefined))

const headers = computed(() => [
    { key: 'name', title: t('items.columns.item'), sortable: true, minWidth: ITEM_COLUMN_MIN_WIDTH },
    ...factions.value.map((faction) => ({
        key: FACTION_SORT[faction],
        title: factionLabel.name(faction),
        sortable: true,
    })),
    { key: 'price', title: t('items.columns.lowest'), sortable: true },
    ...(comparing.value
        ? [{ key: 'spread', title: t('items.columns.spread'), sortable: true, align: 'end' as const }]
        : []),
    { key: 'quantity', title: t('items.columns.listed'), sortable: true, align: 'end' as const },
    { key: 'sold_per_day', title: t('items.columns.sold'), sortable: true, align: 'end' as const },
])

/** Header hints that explain a column; the faction columns name their cities. */
const hints = computed<Record<string, string>>(() => ({
    ...Object.fromEntries(factions.value.map((faction) => [FACTION_SORT[faction], factionLabel.cities(faction)])),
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
        class="card-table"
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
            <ItemName
                :item-id="item.item_id"
                :name="item.name"
                :quality="item.quality"
                :icon-url="item.icon_url"
                :faction="single"
            />
        </template>
        <template v-for="faction in factions" :key="faction" #[`item.${FACTION_SORT[faction]}`]="{ item }">
            <FactionPriceCell :figures="item[faction]" :emphasised="isEmphasised(item, faction, factions)" />
        </template>
        <template #item.price="{ item }">
            <LowestPrice :copper="item.lowest_price" :factions="comparing ? cheapestFactions(item, factions) : []" />
        </template>
        <template #item.spread="{ item }">
            <span v-if="item.spread === null" class="text-medium-emphasis">—</span>
            <MoneyText v-else :copper="item.spread" />
        </template>
        <template #item.quantity="{ item }">
            <span class="tabular">{{ formatCount(totalQuantity(item, factions)) }}</span>
        </template>
        <template #item.sold_per_day="{ item }">
            <span class="tabular">{{ formatCount(totalSoldPerDay(item, factions)) }}</span>
            <span class="visually-hidden">{{ t('items.estimated') }}</span>
        </template>
    </v-data-table-server>
</template>
