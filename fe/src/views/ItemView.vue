<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRulesetItem } from '@/api/hooks/rulesetItems'
import { ApiError } from '@/api/errors'
import QueryState from '@/components/common/QueryState.vue'
import FactionCards from '@/components/item/FactionCards.vue'
import ItemHeader from '@/components/item/ItemHeader.vue'
import ListingsPanel from '@/components/item/ListingsPanel.vue'
import PriceHistory from '@/components/item/PriceHistory.vue'
import VariantSelect from '@/components/item/VariantSelect.vue'
import { useItemVariant } from '@/composables/useItemVariant'
import { usePageTitle } from '@/composables/usePageTitle'
import { useRulesetStore } from '@/stores/ruleset'
import { FACTIONS } from '@/utils/faction'
import { cheapestFactions, listingFactionCount } from '@/utils/itemFigures'
import { mergeVariants } from '@/utils/variants'
import { useRoute } from 'vue-router'

const { t } = useI18n()
const route = useRoute()
const store = useRulesetStore()

const itemId = computed(() => Number(route.params['itemId']))
const query = useRulesetItem(() => store.rulesetKey, itemId)
const item = computed(() => query.data.value)
const unknown = computed(() => query.error.value instanceof ApiError && query.error.value.status === 404)

usePageTitle(() => item.value?.name ?? null)

const variants = computed(() =>
    mergeVariants(item.value ? FACTIONS.map((faction) => item.value?.[faction].variants ?? []) : []),
)
const { variant, setVariant } = useItemVariant(variants)

const houses = computed(() => ({
    alliance: item.value?.alliance.house_id ?? null,
    horde: item.value?.horde.house_id ?? null,
    neutral: item.value?.neutral.house_id ?? null,
}))
const listingHouses = computed(() =>
    FACTIONS.flatMap((faction) => {
        const detail = item.value?.[faction]
        return detail?.house_id == null ? [] : [{ faction, houseId: detail.house_id, empty: detail.min_price === null }]
    }),
)
const cheapest = computed(() => {
    const current = item.value
    return current === undefined || listingFactionCount(current) === 0 ? null : (cheapestFactions(current)[0] ?? null)
})
</script>

<template>
    <section>
        <v-alert v-if="store.rulesetKey === null" type="info" :text="t('ruleset.select')" />
        <v-alert v-else-if="unknown" type="warning" :text="t('item.notKnown')">
            <template #append>
                <v-btn :to="{ name: 'items' }">{{ t('item.backToList') }}</v-btn>
            </template>
        </v-alert>
        <QueryState
            v-else
            :error="query.error.value"
            :pending="query.isPending.value"
            :fetching="query.isFetching.value"
            :has-data="item !== undefined"
            @retry="query.refetch()"
        >
            <template v-if="item">
                <ItemHeader :name="item.name" :quality="item.quality" :icon-url="item.icon_url" />
                <FactionCards :item="item" />
                <VariantSelect
                    v-if="variants.length > 1"
                    :variants="variants"
                    :model-value="variant"
                    @update:model-value="setVariant"
                />
                <PriceHistory :item-id="item.item_id" :variant="variant" :houses="houses" />
                <ListingsPanel
                    :item-id="item.item_id"
                    :variant="variant"
                    :houses="listingHouses"
                    :cheapest="cheapest"
                />
            </template>
        </QueryState>
    </section>
</template>
