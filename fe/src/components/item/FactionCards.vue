<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { RulesetItemDetail } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import { useVariantText } from '@/composables/useVariantText'
import { FACTIONS, type FactionKey } from '@/utils/faction'
import { cheapestOfPrices } from '@/utils/itemFigures'
import { formatCount } from '@/utils/number'
import type { MaybeVariantLabel } from '@/utils/variants'

interface CardFigures {
    min_price: number | null
    quantity: number
    estimated_sold_per_day: number
}

/**
 * One card per faction with its lowest price, the units listed and the estimated sales per day; the
 * cheapest is marked. The figures are those of the item over all its variants, or, when `variant`
 * is given (an item with several variants), those of that variant alone, under a heading that names
 * it (read from `variantLabel`); a faction that does not list it reads "Not listed".
 */
const props = defineProps<{
    item: RulesetItemDetail
    variant?: string | null
    variantLabel?: MaybeVariantLabel
}>()
const { t } = useI18n()
const variantText = useVariantText()

function figuresOf(faction: FactionKey): CardFigures {
    const detail = props.item[faction]
    if (props.variant === null || props.variant === undefined) return detail
    // An entry without a price still has its units and sales; only a faction without the entry has none.
    return (
        detail.variants.find((entry) => entry.variant === props.variant) ?? {
            min_price: null,
            quantity: 0,
            estimated_sold_per_day: 0,
        }
    )
}

const figures = computed(() => ({
    alliance: figuresOf('alliance'),
    horde: figuresOf('horde'),
    neutral: figuresOf('neutral'),
}))
const cheapest = computed<FactionKey[]>(() => {
    const prices = {
        alliance: figures.value.alliance.min_price,
        horde: figures.value.horde.min_price,
        neutral: figures.value.neutral.min_price,
    }
    return FACTIONS.filter((faction) => prices[faction] !== null).length >= 2 ? cheapestOfPrices(prices) : []
})
</script>

<template>
    <p v-if="variant !== null && variant !== undefined" class="faction-cards__variant text-subtitle-1 mb-2">
        {{ variantText(variant, variantLabel ?? null) }}
    </p>
    <div class="faction-cards mb-4">
        <v-card v-for="faction in FACTIONS" :key="faction" variant="outlined" class="pa-3" :data-faction="faction">
            <div class="d-flex align-center justify-space-between ga-2 mb-2">
                <FactionChip :faction="faction" />
                <v-chip v-if="cheapest.includes(faction)" color="success" size="small" label>
                    {{ t('item.cheapest') }}
                </v-chip>
            </div>
            <p v-if="item[faction].house_id === null" class="text-body-2 text-medium-emphasis">
                {{ t('item.noHouse') }}
            </p>
            <template v-else>
                <p v-if="figures[faction].min_price === null" class="text-body-2 text-medium-emphasis">
                    {{ t('item.notListed') }}
                </p>
                <p v-else class="text-h6">
                    <MoneyText :copper="figures[faction].min_price" />
                </p>
                <p class="text-body-2">
                    {{
                        t(
                            'item.unitsListed',
                            { count: formatCount(figures[faction].quantity) },
                            figures[faction].quantity,
                        )
                    }}
                </p>
                <p class="text-body-2">
                    {{ t('item.soldPerDay', { count: formatCount(figures[faction].estimated_sold_per_day) }) }}
                </p>
            </template>
        </v-card>
    </div>
</template>

<style scoped>
.faction-cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
}
</style>
