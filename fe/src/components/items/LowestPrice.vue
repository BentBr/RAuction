<script setup lang="ts">
import type { Faction } from '@/api/types'
import FactionChip from '@/components/common/FactionChip.vue'
import MoneyText from '@/components/common/MoneyText.vue'

/**
 * The lowest price of an item and the house or houses that have it. In a table the price is
 * right-aligned in a part of a fixed minimum width and the badges start in their own part after it,
 * so prices line up on one edge and badges on another; in the card form of a narrow screen they
 * share one line.
 */
defineProps<{ copper: number | null; factions: readonly Faction[] }>()
</script>

<template>
    <div class="lowest-price">
        <span v-if="copper === null" class="lowest-price__price text-medium-emphasis">—</span>
        <template v-else>
            <MoneyText :copper="copper" class="lowest-price__price" />
            <span v-if="factions.length > 0" class="lowest-price__badges">
                <FactionChip v-for="faction in factions" :key="faction" :faction="faction" size="small" />
            </span>
        </template>
    </div>
</template>

<style scoped>
.lowest-price {
    display: grid;
    grid-template-columns: minmax(12ch, max-content) auto;
    align-items: center;
    column-gap: 8px;
}
.lowest-price__price {
    justify-self: end;
    text-align: right;
}
.lowest-price__badges {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
}
/* The card form of a narrow screen: price and badges on one line. */
@media (max-width: 959px) {
    .lowest-price {
        display: flex;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 4px 8px;
    }
}
</style>
