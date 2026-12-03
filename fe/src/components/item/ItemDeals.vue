<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import { useItemDeals } from '@/api/hooks/rulesetDeals'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import { useActiveRuleset } from '@/composables/useActiveRuleset'
import { useListSearchStore } from '@/stores/listSearch'
import { dealSettingsToApi, hasDealSettings, parseDealSettings, validateDealSettings } from '@/utils/dealSettings'
import { formatCount } from '@/utils/number'

/**
 * The suggested buys of the item's chosen variant, one row per house that has one, with the same
 * figures as the suggested buys page (the suggested price after the auction house cut and the
 * deposit for posting the units included). They are scored with the settings of the remembered search of
 * that page (the server defaults when there is none or it is not valid), so an item opened from
 * there shows the deal it was listed with. Nothing shows while there is no suggested buy.
 */
const props = defineProps<{ itemId: number; variant: string }>()
const { t } = useI18n()
const activeRuleset = useActiveRuleset()
const listSearch = useListSearchStore()
const titleId = useId()

const settings = computed(() => {
    const remembered = parseDealSettings(listSearch.searches.deals?.query ?? {})
    return Object.keys(validateDealSettings(remembered, null)).length > 0 ? parseDealSettings({}) : remembered
})
const query = useItemDeals(
    activeRuleset,
    () => props.itemId,
    () => dealSettingsToApi(settings.value),
)
const labels = computed(() => ({
    faction: t('deals.columns.faction'),
    buyUpTo: t('deals.columns.buyUpTo'),
    quantity: t('deals.columns.quantity'),
    cost: t('deals.columns.cost'),
    usual: t('deals.columns.usual'),
    suggested: t('deals.columns.suggested'),
    afterCut: t('deals.columns.afterCut'),
    profit: t('deals.columns.profit'),
    deposit: t('deals.columns.deposit'),
    sold: t('deals.columns.sold'),
}))
/** The columns whose figures are counts, set at the end of the cell. */
const END_ALIGNED: readonly string[] = ['quantity', 'sold']
const deals = computed(() => (query.data.value ?? []).filter((deal) => deal.variant === props.variant))
</script>

<template>
    <v-card v-if="deals.length > 0" class="item-deals mb-4" variant="outlined">
        <v-card-title :id="titleId" class="text-subtitle-1">{{ t('item.deals.title') }}</v-card-title>
        <v-card-subtitle class="item-deals__note">
            {{ hasDealSettings(settings) ? t('item.deals.withSettings') : t('item.deals.withDefaults') }}
        </v-card-subtitle>
        <v-table density="compact" class="item-deals__table stack-table" :aria-labelledby="titleId">
            <thead role="rowgroup">
                <tr role="row">
                    <th
                        v-for="(label, column) in labels"
                        :key="column"
                        role="columnheader"
                        scope="col"
                        :class="{ 'text-end': END_ALIGNED.includes(column) }"
                    >
                        {{ label }}
                    </th>
                </tr>
            </thead>
            <tbody role="rowgroup">
                <tr v-for="deal in deals" :key="deal.house_id" role="row">
                    <td role="cell" :data-label="labels.faction">
                        <FactionChip :faction="deal.faction" size="small" />
                    </td>
                    <td role="cell" :data-label="labels.buyUpTo"><MoneyText :copper="deal.buy_up_to" /></td>
                    <td role="cell" :data-label="labels.quantity" class="text-end tabular">
                        {{ formatCount(deal.quantity) }}
                    </td>
                    <td role="cell" :data-label="labels.cost"><MoneyText :copper="deal.cost" /></td>
                    <td role="cell" :data-label="labels.usual"><MoneyText :copper="deal.reference_price" /></td>
                    <td role="cell" :data-label="labels.suggested"><MoneyText :copper="deal.suggested_price" /></td>
                    <td role="cell" :data-label="labels.afterCut"><MoneyText :copper="deal.net_price" /></td>
                    <td role="cell" :data-label="labels.profit">
                        <MoneyText :copper="deal.expected_profit" class="item-deals__profit font-weight-bold" />
                    </td>
                    <td role="cell" :data-label="labels.deposit"><MoneyText :copper="deal.deposit" /></td>
                    <td role="cell" :data-label="labels.sold" class="text-end tabular">
                        {{ formatCount(deal.estimated_sold_per_day) }}
                    </td>
                </tr>
            </tbody>
        </v-table>
    </v-card>
</template>

<style scoped>
.item-deals__note {
    white-space: normal;
}
.item-deals__table :deep(th),
.item-deals__table :deep(td) {
    white-space: nowrap;
}
.item-deals__profit :deep(span) {
    color: rgb(var(--v-theme-success));
}
</style>
