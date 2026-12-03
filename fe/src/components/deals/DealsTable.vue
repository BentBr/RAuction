<script setup lang="ts">
import { mdiInformationOutline } from '@mdi/js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { RulesetDeal } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import ItemName from '@/components/items/ItemName.vue'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { formatCount } from '@/utils/number'
import { bpsAsPercent } from '@/utils/percent'
import { ITEM_COLUMN_MIN_WIDTH } from '@/utils/tableLayout'

/**
 * One page of suggested buys in the order the server ranks them (best first), with the page totals
 * below. Next to the suggested price stands what the seller receives of it after the auction house
 * cut; the discount is the server's, measured after that cut; the deposit for posting the units has
 * its own column and is no part of the profit.
 */
const props = defineProps<{ deals: RulesetDeal[]; total: number }>()
const { t } = useI18n()
const { page, size, setPage, setSize } = usePagination()

const headers = computed(() => [
    { key: 'name', title: t('deals.columns.item'), sortable: false, minWidth: ITEM_COLUMN_MIN_WIDTH },
    { key: 'faction', title: t('deals.columns.faction'), sortable: false },
    { key: 'buy_up_to', title: t('deals.columns.buyUpTo'), sortable: false },
    { key: 'quantity', title: t('deals.columns.quantity'), sortable: false, align: 'end' as const },
    { key: 'cost', title: t('deals.columns.cost'), sortable: false },
    { key: 'reference_price', title: t('deals.columns.usual'), sortable: false },
    { key: 'suggested_price', title: t('deals.columns.suggested'), sortable: false },
    { key: 'net_price', title: t('deals.columns.afterCut'), sortable: false },
    { key: 'expected_profit', title: t('deals.columns.profit'), sortable: false },
    { key: 'discount', title: t('deals.columns.discount'), sortable: false, align: 'end' as const },
    { key: 'deposit', title: t('deals.columns.deposit'), sortable: false },
    { key: 'estimated_sold_per_day', title: t('deals.columns.sold'), sortable: false, align: 'end' as const },
    { key: 'days', title: t('deals.columns.days'), sortable: false, align: 'end' as const },
])

const totalCost = computed(() => props.deals.reduce((sum, deal) => sum + deal.cost, 0))
const totalProfit = computed(() => props.deals.reduce((sum, deal) => sum + deal.expected_profit, 0))

/** One row per item, variant and house. */
function rowKey(deal: RulesetDeal): string {
    return `${String(deal.house_id)}:${String(deal.item_id)}:${deal.variant}`
}
</script>

<template>
    <v-data-table-server
        class="card-table"
        :headers="headers"
        :items="deals"
        :items-length="total"
        :page="page"
        :items-per-page="size"
        :items-per-page-options="[...PAGE_SIZES]"
        :no-data-text="t('common.noRowsOnPage')"
        :item-value="rowKey"
        mobile-breakpoint="md"
        @update:page="setPage"
        @update:items-per-page="setSize"
    >
        <template #item.name="{ item }">
            <ItemName
                :item-id="item.item_id"
                :name="item.name"
                :quality="item.quality"
                :icon-url="item.icon_url"
                :variant="item.variant"
                :variant-label="item.variant_label"
                :faction="item.faction"
            />
        </template>
        <template #item.faction="{ item }">
            <FactionChip :faction="item.faction" size="small" />
        </template>
        <template #item.buy_up_to="{ item }">
            <MoneyText :copper="item.buy_up_to" />
        </template>
        <template #item.quantity="{ item }">
            <span class="tabular">{{ formatCount(item.quantity) }}</span>
            <span
                v-if="item.capped_by_cost"
                class="deal-capped"
                role="img"
                tabindex="0"
                :aria-label="t('deals.cappedByCost')"
            >
                <v-icon :icon="mdiInformationOutline" size="small" />
                <v-tooltip activator="parent" location="bottom" :text="t('deals.cappedByCost')" />
            </span>
        </template>
        <template #item.cost="{ item }">
            <MoneyText :copper="item.cost" />
        </template>
        <template #item.reference_price="{ item }">
            <MoneyText :copper="item.reference_price" />
        </template>
        <template #item.suggested_price="{ item }">
            <MoneyText :copper="item.suggested_price" />
        </template>
        <template #item.net_price="{ item }">
            <MoneyText :copper="item.net_price" />
        </template>
        <template #item.expected_profit="{ item }">
            <MoneyText :copper="item.expected_profit" class="deal-profit font-weight-bold" />
        </template>
        <template #item.discount="{ item }">
            <span class="tabular nowrap">{{ t('deals.percent', { value: bpsAsPercent(item.discount_bps) }) }}</span>
        </template>
        <template #item.deposit="{ item }">
            <MoneyText :copper="item.deposit" />
        </template>
        <template #item.estimated_sold_per_day="{ item }">
            <span class="tabular">{{ formatCount(item.estimated_sold_per_day) }}</span>
            <span class="visually-hidden">{{ t('deals.estimated') }}</span>
        </template>
        <template #item.days="{ item }">
            <span class="tabular">{{ formatCount(item.days) }}</span>
        </template>
        <template #bottom>
            <p v-if="deals.length > 0" class="deals-total text-body-2 px-4 pt-3">
                <i18n-t keypath="deals.pageTotal" scope="global">
                    <template #cost><MoneyText :copper="totalCost" /></template>
                    <template #profit
                        ><MoneyText :copper="totalProfit" class="deal-profit font-weight-bold"
                    /></template>
                </i18n-t>
            </p>
            <v-data-table-footer :items-per-page-options="[...PAGE_SIZES]" />
        </template>
    </v-data-table-server>
</template>

<style scoped>
.deal-capped {
    margin-inline-start: 4px;
    cursor: help;
    color: rgb(var(--v-theme-warning));
}
.deal-profit :deep(span) {
    color: rgb(var(--v-theme-success));
}
</style>
