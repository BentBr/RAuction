<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessageKey } from '@/api/errors'
import { useMarkets } from '@/api/hooks/markets'
import { useMarketStore } from '@/stores/market'
import { formatCount } from '@/utils/number'

const { t } = useI18n()
const store = useMarketStore()
const { data: markets, error, isPending } = useMarkets()

watch(
    markets,
    (list) => {
        store.reconcile(list ?? [])
    },
    { immediate: true },
)

// Empty auction houses are kept in the database but not offered.
const items = computed(() =>
    (markets.value ?? [])
        .filter((market) => !market.empty)
        .map((market) => ({
            value: market.house_id,
            title: t('market.option', { name: market.name, id: market.house_id }),
            props: {
                subtitle: t('market.counts', {
                    items: formatCount(market.items.listing_count),
                    commodities: formatCount(market.commodities.listing_count),
                }),
            },
        })),
)
</script>

<template>
    <v-select
        class="market-picker"
        :label="t('market.label')"
        :items="items"
        :model-value="store.houseId"
        :loading="isPending"
        :no-data-text="t('market.none')"
        :error-messages="error ? [t(errorMessageKey(error))] : []"
        hide-details="auto"
        @update:model-value="store.setHouse"
    />
</template>

<style scoped>
.market-picker {
    max-width: 280px;
}
</style>
