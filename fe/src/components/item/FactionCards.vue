<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import type { RulesetItemDetail } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import { FACTIONS } from '@/utils/faction'
import { cheapestFactions, listingFactionCount } from '@/utils/itemFigures'
import { formatCount } from '@/utils/number'

/** One card per faction with its lowest price, the units listed and the estimated sales per day; the cheapest is marked. */
const props = defineProps<{ item: RulesetItemDetail }>()
const { t } = useI18n()

const cheapest = (): string[] => (listingFactionCount(props.item) >= 2 ? cheapestFactions(props.item) : [])
</script>

<template>
    <div class="faction-cards mb-4">
        <v-card v-for="faction in FACTIONS" :key="faction" variant="outlined" class="pa-3" :data-faction="faction">
            <div class="d-flex align-center justify-space-between ga-2 mb-2">
                <FactionChip :faction="faction" />
                <v-chip v-if="cheapest().includes(faction)" color="success" size="small" label>
                    {{ t('item.cheapest') }}
                </v-chip>
            </div>
            <p v-if="item[faction].house_id === null" class="text-body-2 text-medium-emphasis">
                {{ t('item.noHouse') }}
            </p>
            <template v-else>
                <p v-if="item[faction].min_price === null" class="text-body-2 text-medium-emphasis">
                    {{ t('item.notListed') }}
                </p>
                <p v-else class="text-h6">
                    <MoneyText :copper="item[faction].min_price" />
                </p>
                <p class="text-body-2">
                    {{ t('item.unitsListed', { count: formatCount(item[faction].quantity) }) }}
                </p>
                <p class="text-body-2">
                    {{ t('item.soldPerDay', { count: formatCount(item[faction].estimated_sold_per_day) }) }}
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
