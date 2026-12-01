<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ItemTooltip } from '@/api/types'
import CoinAmount from '@/components/common/CoinAmount.vue'
import { useVariantStatsText } from '@/composables/useVariantText'
import { tooltipQualityVar } from '@/utils/quality'
import { tooltipTitle } from '@/utils/tooltip'
import type { MaybeVariantLabel } from '@/utils/variants'

/**
 * An item's tooltip as the game shows it: the name in the quality colour, the item level, then the
 * lines of the item in the game's order. A variant label adds its suffix to the name and says which
 * random enchantment stats the variant carries (the amounts are not known). An item without stored
 * details shows the catalogue header and a note. Every line is plain text in reading order; the
 * colour of an equip bonus is backed by a hidden "bonus" marker.
 */
const props = defineProps<{ item: ItemTooltip; variantLabel?: MaybeVariantLabel | undefined }>()
const { t } = useI18n()
const statsText = useVariantStatsText()

const tip = computed(() => props.item.tooltip)
const title = computed(() => tooltipTitle(props.item.name, props.variantLabel))

type Pair = readonly [string | null, string | null]
/** Lines with a left and a right part: the slot beside the type, the damage beside the speed. */
const pairs = computed<Pair[]>(() => {
    const parts = tip.value
    if (parts === null) return []
    const all: Pair[] = [
        [parts.slot, parts.item_type],
        [parts.damage, parts.speed],
    ]
    return all.filter(([left, right]) => left !== null || right !== null)
})

function present(values: readonly (string | null)[]): string[] {
    return values.filter((value): value is string => value !== null && value !== '')
}

const heading = computed(() => present([tip.value?.binding ?? null, tip.value?.unique ?? null]))
const figures = computed(() => present([tip.value?.dps ?? null, tip.value?.armor ?? null, tip.value?.block ?? null]))
const afterReagents = computed(() => present([tip.value?.crafting_reagent ?? null, tip.value?.starts_quest ?? null]))

const enchantStats = computed(() => statsText(props.variantLabel?.stats ?? []))
const scalingLevel = computed(() => props.variantLabel?.level ?? null)
const price = computed(() => ((tip.value?.sell_price ?? 0) > 0 ? (tip.value?.sell_price ?? 0) : null))
</script>

<template>
    <div class="tooltip" :style="{ '--quality': tooltipQualityVar(item.quality) }">
        <p class="tooltip__name">{{ title }}</p>
        <p v-if="tip?.name_note" class="tooltip__note tooltip__muted">{{ tip.name_note }}</p>
        <p v-if="item.level > 0" class="tooltip__level">{{ t('tooltip.itemLevel', { level: item.level }) }}</p>
        <template v-if="tip">
            <p v-for="(line, index) in heading" :key="index" class="tooltip__line">{{ line }}</p>
            <p v-for="([left, right], index) in pairs" :key="index" class="tooltip__pair">
                <span>{{ left }}</span>
                <span>{{ right }}</span>
            </p>
            <p v-for="(line, index) in figures" :key="index" class="tooltip__line">{{ line }}</p>
            <p
                v-for="stat in tip.stats"
                :key="stat.text"
                class="tooltip__stat"
                :class="{ 'tooltip__stat--bonus': stat.equip_bonus }"
            >
                {{ stat.text }}<span v-if="stat.equip_bonus" class="visually-hidden"> {{ t('tooltip.bonus') }}</span>
            </p>
            <template v-if="variantLabel">
                <p v-if="enchantStats !== ''" class="tooltip__enchant tooltip__bonus">
                    {{ t('tooltip.randomEnchantment', { stats: enchantStats }) }}
                </p>
                <p v-if="scalingLevel !== null" class="tooltip__scaling tooltip__bonus">
                    {{ t('tooltip.scalingLevel', { level: scalingLevel }) }}
                </p>
                <p v-if="enchantStats !== ''" class="tooltip__enchant-note tooltip__muted">
                    {{ t('tooltip.amountsUnknown') }}
                </p>
            </template>
            <p v-for="(effect, index) in tip.effects" :key="index" class="tooltip__effect tooltip__bonus">
                {{ effect }}
            </p>
            <div v-if="tip.set" class="tooltip__set">
                <p class="tooltip__set-title">{{ tip.set.title ?? tip.set.name }}</p>
                <p v-for="(name, index) in tip.set.items" :key="index" class="tooltip__set-item tooltip__muted">
                    {{ name }}
                </p>
                <p v-for="(effect, index) in tip.set.effects" :key="index" class="tooltip__set-effect tooltip__bonus">
                    {{ effect }}
                </p>
            </div>
            <p v-if="tip.container" class="tooltip__line">{{ tip.container }}</p>
            <template v-if="tip.reagents.length > 0">
                <p class="tooltip__reagents-title">{{ t('tooltip.reagents') }}</p>
                <p v-for="(reagent, index) in tip.reagents" :key="index" class="tooltip__reagent">{{ reagent }}</p>
            </template>
            <p v-for="(line, index) in afterReagents" :key="index" class="tooltip__line">{{ line }}</p>
            <p v-if="tip.durability" class="tooltip__line">{{ tip.durability }}</p>
            <p v-for="(line, index) in tip.requirements" :key="index" class="tooltip__line">{{ line }}</p>
            <p v-if="tip.description" class="tooltip__description">
                {{ t('tooltip.description', { text: tip.description }) }}
            </p>
            <p v-if="price !== null" class="tooltip__sell">
                {{ t('tooltip.sellPrice') }} <CoinAmount :copper="price" />
            </p>
            <p v-if="tip.source === 'classic'" class="tooltip__footer tooltip__muted">
                {{ t('tooltip.classicFallback') }}
            </p>
        </template>
        <template v-else>
            <p v-if="item.required_level > 0" class="tooltip__required">
                {{ t('tooltip.requiredLevel', { level: item.required_level }) }}
            </p>
            <p class="tooltip__empty tooltip__muted">
                {{ t(item.fetched_at === null ? 'tooltip.noDetails' : 'tooltip.noDetailsExist') }}
            </p>
        </template>
    </div>
</template>

<style scoped>
.tooltip {
    width: 100%;
    color: rgb(var(--v-theme-tooltip-text));
    font-size: 0.84rem;
    line-height: 1.3;
    overflow-wrap: anywhere;
}
.tooltip p {
    margin: 0;
}
.tooltip__name {
    color: rgb(var(--quality));
    font-size: 1rem;
    font-weight: 600;
}
.tooltip__level,
.tooltip__set-title {
    color: rgb(var(--v-theme-tooltip-gold));
}
.tooltip__pair {
    display: flex;
    justify-content: space-between;
    gap: 16px;
}
.tooltip__pair span:last-child {
    text-align: right;
}
.tooltip__bonus,
.tooltip__stat--bonus {
    color: rgb(var(--v-theme-tooltip-bonus));
}
.tooltip__description {
    color: rgb(var(--v-theme-tooltip-gold));
    white-space: pre-line;
}
.tooltip__muted {
    color: rgb(var(--v-theme-tooltip-muted));
}
.tooltip__footer {
    font-size: 0.75rem;
}
.tooltip__set,
.tooltip__sell,
.tooltip__footer,
.tooltip__empty,
.tooltip__enchant-note {
    margin-top: 6px !important;
}
</style>
