<script setup lang="ts">
import { computed } from 'vue'

import type { Faction } from '@/api/types'
import ItemIcon from '@/components/common/ItemIcon.vue'
import ItemTooltipTrigger from '@/components/common/ItemTooltipTrigger.vue'
import { useRulesetTo } from '@/composables/useRulesetTo'
import { useVariantText } from '@/composables/useVariantText'
import { qualityVar } from '@/utils/quality'
import type { VariantLabel } from '@/utils/variants'

/**
 * An item's icon and name in its quality colour, linking to the item page. A `variant` other than
 * the plain item (empty) opens that variant and shows as a small caption, read from its `variantLabel`
 * (the raw key when there is none). A `faction` opens the
 * item page on that house. Hovering or focusing it shows the item's tooltip, for the variant when one is given.
 */
const props = defineProps<{
    itemId: number
    name: string
    quality: string | null
    iconUrl: string | null
    variant?: string
    variantLabel?: VariantLabel | null
    faction?: Faction | undefined
}>()

const rulesetTo = useRulesetTo()
const variantText = useVariantText()
const query = computed(() => ({
    ...(props.variant ? { variant: props.variant } : {}),
    ...(props.faction ? { faction: props.faction } : {}),
}))
</script>

<template>
    <ItemTooltipTrigger :item-id="itemId" :name="name" :quality="quality" :variant-label="variantLabel ?? null">
        <template #default="{ describedby }">
            <router-link
                :to="rulesetTo({ name: 'item', params: { itemId }, query })"
                class="item-name"
                :style="{ '--quality': qualityVar(quality) }"
                :aria-describedby="describedby"
            >
                <ItemIcon :url="iconUrl" :quality="quality" />
                <span class="item-name__label">
                    <span class="item-name__text">{{ name }}</span>
                    <span v-if="variant" class="item-name__variant text-caption text-medium-emphasis">{{
                        variantText(variant, variantLabel ?? null)
                    }}</span>
                </span>
            </router-link>
        </template>
    </ItemTooltipTrigger>
</template>

<style scoped>
.item-name {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    text-decoration: none;
}
.item-name__label {
    display: flex;
    flex-direction: column;
    min-width: 0;
}
.item-name__text {
    color: rgb(var(--quality));
    font-weight: 500;
    /* Break between words; a single word breaks only when it alone is wider than the cell. */
    overflow-wrap: break-word;
}
.item-name__variant {
    overflow-wrap: anywhere;
}
.item-name:hover .item-name__text,
.item-name:focus-visible .item-name__text {
    text-decoration: underline;
}
</style>
