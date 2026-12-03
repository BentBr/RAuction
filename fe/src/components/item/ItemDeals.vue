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
 * figures as the suggested buys page. They are scored with the settings of the remembered search of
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
const deals = computed(() => (query.data.value ?? []).filter((deal) => deal.variant === props.variant))
</script>

<template>
    <v-card v-if="deals.length > 0" class="item-deals mb-4" variant="outlined">
        <v-card-title :id="titleId" class="text-subtitle-1">{{ t('item.deals.title') }}</v-card-title>
        <v-card-subtitle class="item-deals__note">
            {{ hasDealSettings(settings) ? t('item.deals.withSettings') : t('item.deals.withDefaults') }}
        </v-card-subtitle>
        <v-table density="compact" class="item-deals__table" :aria-labelledby="titleId">
            <thead>
                <tr>
                    <th scope="col">{{ t('deals.columns.faction') }}</th>
                    <th scope="col">{{ t('deals.columns.buyUpTo') }}</th>
                    <th scope="col" class="text-end">{{ t('deals.columns.quantity') }}</th>
                    <th scope="col">{{ t('deals.columns.cost') }}</th>
                    <th scope="col">{{ t('deals.columns.usual') }}</th>
                    <th scope="col">{{ t('deals.columns.suggested') }}</th>
                    <th scope="col">{{ t('deals.columns.profit') }}</th>
                    <th scope="col" class="text-end">{{ t('deals.columns.sold') }}</th>
                </tr>
            </thead>
            <tbody>
                <tr v-for="deal in deals" :key="deal.house_id">
                    <td><FactionChip :faction="deal.faction" size="small" /></td>
                    <td><MoneyText :copper="deal.buy_up_to" /></td>
                    <td class="text-end tabular">{{ formatCount(deal.quantity) }}</td>
                    <td><MoneyText :copper="deal.cost" /></td>
                    <td><MoneyText :copper="deal.reference_price" /></td>
                    <td><MoneyText :copper="deal.suggested_price" /></td>
                    <td><MoneyText :copper="deal.expected_profit" class="item-deals__profit font-weight-bold" /></td>
                    <td class="text-end tabular">{{ formatCount(deal.estimated_sold_per_day) }}</td>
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
