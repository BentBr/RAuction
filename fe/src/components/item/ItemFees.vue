<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import type { RulesetItemDetail } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'
import { FACTIONS } from '@/utils/faction'
import { bpsAsPercent } from '@/utils/percent'

/**
 * The auction house fees of selling one unit of the item, a row per faction: that house's lowest
 * price, the cut the house keeps of it with its rate, what the seller receives and the deposit for
 * posting one unit with its rate. A faction that lists nothing keeps its rates and the deposit and
 * has no price figures; the deposit is missing while the item's vendor price is not known. The
 * figures are those of the item over all its variants, which `anyVariant` (an item with several
 * variants) says in the text.
 */
const props = defineProps<{ item: RulesetItemDetail; anyVariant?: boolean }>()
const { t } = useI18n()
const titleId = useId()

const labels = computed(() => ({
    faction: t('item.fees.faction'),
    lowest: t('item.fees.lowest'),
    cut: t('item.fees.cut'),
    receives: t('item.fees.receives'),
    deposit: t('item.fees.deposit'),
}))
const rows = computed(() =>
    FACTIONS.map((faction) => {
        const { min_price: lowest, fees } = props.item[faction]
        return {
            faction,
            lowest,
            fees,
            cutRate: t('item.fees.cutRate', { rate: bpsAsPercent(fees.cut_bps) }),
            depositRate: t('item.fees.depositRate', { rate: bpsAsPercent(fees.deposit_bps) }),
        }
    }),
)
</script>

<template>
    <v-card class="item-fees mb-4" variant="outlined">
        <v-card-title :id="titleId" class="text-subtitle-1">{{ t('item.fees.title') }}</v-card-title>
        <v-card-subtitle class="item-fees__note">
            {{ t('item.fees.perUnit') }}
            <template v-if="anyVariant">{{ t('item.fees.anyVariant') }}</template>
        </v-card-subtitle>
        <v-table density="compact" class="item-fees__table stack-table" :aria-labelledby="titleId">
            <thead role="rowgroup">
                <tr role="row">
                    <th v-for="(label, column) in labels" :key="column" role="columnheader" scope="col">{{ label }}</th>
                </tr>
            </thead>
            <tbody role="rowgroup">
                <tr v-for="row in rows" :key="row.faction" role="row" :data-fees="row.faction">
                    <td role="cell" :data-label="labels.faction">
                        <FactionChip :faction="row.faction" size="small" />
                    </td>
                    <td role="cell" :data-label="labels.lowest"><MoneyText :copper="row.lowest" /></td>
                    <td role="cell" :data-label="labels.cut">
                        <span>
                            <MoneyText :copper="row.fees.cut" />{{ ' ' }}
                            <span class="text-medium-emphasis">{{ row.cutRate }}</span>
                        </span>
                    </td>
                    <td role="cell" :data-label="labels.receives">
                        <MoneyText :copper="row.fees.net_price" class="font-weight-bold" />
                    </td>
                    <td role="cell" :data-label="labels.deposit">
                        <span>
                            <MoneyText :copper="row.fees.deposit" />{{ ' ' }}
                            <span class="text-medium-emphasis">{{ row.depositRate }}</span>
                        </span>
                    </td>
                </tr>
            </tbody>
        </v-table>
        <p class="item-fees__footnote text-caption text-medium-emphasis px-4 py-2">{{ t('item.fees.footnote') }}</p>
    </v-card>
</template>

<style scoped>
.item-fees__note {
    white-space: normal;
}
.item-fees__table :deep(th),
.item-fees__table :deep(td) {
    white-space: nowrap;
}
</style>
