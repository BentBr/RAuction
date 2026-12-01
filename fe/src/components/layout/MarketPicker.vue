<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessageKey } from '@/api/errors'
import { useMarkets } from '@/api/hooks/markets'
import { useMarketLabel } from '@/composables/useMarketLabel'
import { useMarketStore } from '@/stores/market'

const { t } = useI18n()
const label = useMarketLabel()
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
            title: label.title(market),
            props: { subtitle: label.subtitle(market) },
        })),
)
</script>

<template>
    <v-select
        class="market-picker"
        :aria-label="t('market.label')"
        :placeholder="t('market.label')"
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
