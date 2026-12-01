<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRulesetItem } from '@/api/hooks/rulesetItems'
import { ApiError } from '@/api/errors'
import QueryState from '@/components/common/QueryState.vue'
import RulesetGate from '@/components/common/RulesetGate.vue'
import FactionCards from '@/components/item/FactionCards.vue'
import ItemDetails from '@/components/item/ItemDetails.vue'
import ItemHeader from '@/components/item/ItemHeader.vue'
import ListingsPanel from '@/components/item/ListingsPanel.vue'
import PriceHistory from '@/components/item/PriceHistory.vue'
import VariantSelect from '@/components/item/VariantSelect.vue'
import { useItemVariant } from '@/composables/useItemVariant'
import { usePageTitle } from '@/composables/usePageTitle'
import { useRulesetTo } from '@/composables/useRulesetTo'
import { useActiveRuleset } from '@/composables/useActiveRuleset'
import { previousPage } from '@/router/previousPage'
import { FACTIONS } from '@/utils/faction'
import { cheapestOfPrices } from '@/utils/itemFigures'
import { isItemId } from '@/utils/number'
import { rulesetParam } from '@/utils/rulesetParam'
import { defaultVariant, mergeVariants, variantLabels, variantPrices } from '@/utils/variants'
import { useRoute, useRouter } from 'vue-router'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const activeRuleset = useActiveRuleset()
const rulesetTo = useRulesetTo()

// The list the user came from, with its filters, when the previous page is the item list of the
// ruleset the address names now; else the plain list of that ruleset.
const backToList = computed(() => {
    const previous = previousPage(router)
    if (previous !== null) {
        const from = new URL(previous, 'http://app')
        if (from.pathname === '/items' && from.searchParams.get('ruleset') === rulesetParam(route.query))
            return previous
    }
    return rulesetTo({ name: 'items' })
})

const itemId = computed(() => Number(route.params['itemId']))
const query = useRulesetItem(activeRuleset, itemId)
const item = computed(() => query.data.value)
// An id the API cannot take is an item no ruleset knows.
const unknown = computed(
    () => !isItemId(itemId.value) || (query.error.value instanceof ApiError && query.error.value.status === 404),
)

const variantLists = computed(() => FACTIONS.map((faction) => item.value?.[faction].variants ?? []))
const variants = computed(() => mergeVariants(variantLists.value))
const labels = computed(() => variantLabels(variantLists.value))
const { variant, setVariant } = useItemVariant(variants, () => defaultVariant(variantLists.value))
const variantLabel = computed(() => labels.value.get(variant.value) ?? null)

// A named variant is part of the document title ("Bandit Boots of the Monkey").
usePageTitle(() => {
    const name = item.value?.name ?? null
    const suffix = variantLabel.value?.name ?? null
    return name === null || suffix === null ? name : t('item.documentTitle', { name, variant: suffix })
})

const houses = computed(() => ({
    alliance: item.value?.alliance.house_id ?? null,
    horde: item.value?.horde.house_id ?? null,
    neutral: item.value?.neutral.house_id ?? null,
}))

// The listings are those of the chosen variant: whether a house lists it, and where it is cheapest.
const prices = computed(() => {
    const current = item.value
    return current === undefined
        ? null
        : variantPrices({ alliance: current.alliance, horde: current.horde, neutral: current.neutral }, variant.value)
})
const listingHouses = computed(() =>
    FACTIONS.flatMap((faction) => {
        const houseId = item.value?.[faction].house_id ?? null
        return houseId === null ? [] : [{ faction, houseId, empty: (prices.value?.[faction] ?? null) === null }]
    }),
)
const cheapest = computed(() => (prices.value === null ? null : (cheapestOfPrices(prices.value)[0] ?? null)))
</script>

<template>
    <section>
        <RulesetGate>
            <v-alert v-if="unknown" type="warning" :text="t('item.notKnown')">
                <template #append>
                    <v-btn :to="backToList">{{ t('item.backToList') }}</v-btn>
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
                    <div class="item-top mb-4">
                        <ItemHeader
                            class="item-top__header"
                            :name="item.name"
                            :quality="item.quality"
                            :icon-url="item.icon_url"
                        />
                        <ItemDetails
                            class="item-top__details"
                            :item-id="item.item_id"
                            :name="item.name"
                            :quality="item.quality"
                            :variant-label="variantLabel"
                        />
                        <div class="item-top__figures">
                            <FactionCards
                                :item="item"
                                :variant="variants.length > 1 ? variant : null"
                                :variant-label="variantLabel"
                            />
                            <VariantSelect
                                v-if="variants.length > 1"
                                :variants="variants"
                                :labels="labels"
                                :model-value="variant"
                                @update:model-value="setVariant"
                            />
                        </div>
                    </div>
                    <PriceHistory :item-id="item.item_id" :variant="variant" :houses="houses" />
                    <ListingsPanel
                        :item-id="item.item_id"
                        :variant="variant"
                        :houses="listingHouses"
                        :cheapest="cheapest"
                    />
                </template>
            </QueryState>
        </RulesetGate>
    </section>
</template>

<style scoped>
/* The details sit beside the header and the figures on a wide screen and under the header on a narrow one. */
.item-top {
    display: grid;
    gap: 0 24px;
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas: 'header' 'details' 'figures';
}
.item-top__header {
    grid-area: header;
}
.item-top__details {
    grid-area: details;
    margin-bottom: 16px;
}
.item-top__figures {
    grid-area: figures;
    min-width: 0;
}
@media (min-width: 960px) {
    .item-top {
        grid-template-columns: minmax(0, 1fr) 352px;
        grid-template-areas: 'header details' 'figures details';
        grid-template-rows: auto 1fr;
    }
    .item-top__details {
        margin-bottom: 0;
        align-self: start;
    }
}
</style>
