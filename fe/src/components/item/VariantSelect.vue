<script setup lang="ts">
import { computed, ref, useId, watchPostEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { VAutocomplete, VSelect } from 'vuetify/components'

import { useVariantText } from '@/composables/useVariantText'
import { matchesVariant, type MaybeVariantLabel, sortVariantOptions } from '@/utils/variants'

/**
 * Choose a variant of the item. Each reads by its name, stats and level (the plain item "Standard",
 * a variant without a label by its key); the raw key is the option's tooltip. The plain item comes
 * first, then the others by name and level. Where several variants read the same, the raw key is
 * shown as a second line too. Shown by the page only when there is more than one, and with a search
 * field (by name or level) when there are many.
 */
const props = defineProps<{
    variants: readonly string[]
    labels: ReadonlyMap<string, MaybeVariantLabel>
    modelValue: string
}>()
const emit = defineEmits<{ 'update:modelValue': [variant: string] }>()

/** More variants than this get a search field. */
const SEARCH_FROM = 10
const { t } = useI18n()
const variantText = useVariantText()

interface Option {
    title: string
    value: string
    subtitle?: string
}

const items = computed<Option[]>(() => {
    const titles = sortVariantOptions(props.variants, props.labels).map((key) => ({
        key,
        title: variantText(key, props.labels.get(key) ?? null),
    }))
    const counts = new Map<string, number>()
    for (const { title } of titles) counts.set(title, (counts.get(title) ?? 0) + 1)
    return titles.map(({ key, title }) =>
        (counts.get(title) ?? 0) > 1 ? { title, value: key, subtitle: key } : { title, value: key },
    )
})
const keyShown = computed(() => new Set(items.value.filter((option) => option.subtitle).map((option) => option.value)))
const descriptionId = useId()
// The field shows the selected variant on one clipped line; its full text is also read from here.
const description = computed(() => {
    const chosen = items.value.find((option) => option.value === props.modelValue)
    if (chosen === undefined) return ''
    return chosen.subtitle === undefined ? chosen.title : `${chosen.title}${t('common.separator')}${chosen.value}`
})
const root = ref<HTMLElement | null>(null)
// Vuetify keeps attributes off its combobox element, so the description is attached to it here.
watchPostEffect(() => {
    const field = root.value?.querySelector('[role="combobox"]')
    if (description.value === '') field?.removeAttribute('aria-describedby')
    else field?.setAttribute('aria-describedby', descriptionId)
})
const searchable = computed(() => props.variants.length > SEARCH_FROM)

function optionProps(option: Option): { subtitle?: string } {
    return option.subtitle === undefined ? {} : { subtitle: option.subtitle }
}

function filter(_value: unknown, query: string, option?: { raw: Option }): boolean {
    return option === undefined || matchesVariant(option.raw.title, query)
}
</script>

<template>
    <div ref="root">
        <component
            :is="searchable ? VAutocomplete : VSelect"
            :model-value="modelValue"
            :items="items"
            :label="t('item.variant')"
            density="compact"
            variant="outlined"
            hide-details
            :custom-filter="filter"
            :item-props="optionProps"
            class="variant-select mb-4"
            @update:model-value="emit('update:modelValue', String($event))"
        >
            <template #selection="{ item }">
                <span class="variant-select__selection" :title="item.value || undefined">
                    <span class="variant-select__text">{{ item.title }}</span>
                    <small v-if="keyShown.has(item.value)" class="variant-select__key text-medium-emphasis">
                        {{ item.value }}
                    </small>
                </span>
            </template>
            <template #item="{ props: option, item }">
                <v-list-item v-bind="option">
                    <template #title>
                        <span :title="item.value || undefined">{{ item.title }}</span>
                    </template>
                </v-list-item>
            </template>
        </component>
        <span :id="descriptionId" class="visually-hidden">{{ description }}</span>
    </div>
</template>

<style scoped>
.variant-select {
    max-width: 420px;
}
.variant-select__selection {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
    overflow: hidden;
}
.variant-select__text,
.variant-select__key {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.variant-select__key {
    font-size: 0.7rem;
}
</style>
