<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { VAutocomplete, VSelect } from 'vuetify/components'

import { useVariantText } from '@/composables/useVariantText'
import { type MaybeVariantLabel, sortVariantOptions } from '@/utils/variants'

/**
 * Choose a variant of the item. Each reads by its name, stats and level (the plain item "Standard",
 * a variant without a label by its key); the raw key is the option's tooltip. The plain item comes
 * first, then the others by name and level. Shown by the page only when there is more than one, and
 * with a search field (by name or level) when there are many.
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

const items = computed(() =>
    sortVariantOptions(props.variants, props.labels).map((key) => ({
        title: variantText(key, props.labels.get(key) ?? null),
        value: key,
    })),
)
const searchable = computed(() => props.variants.length > SEARCH_FROM)
</script>

<template>
    <component
        :is="searchable ? VAutocomplete : VSelect"
        :model-value="modelValue"
        :items="items"
        :label="t('item.variant')"
        density="compact"
        variant="outlined"
        hide-details
        class="variant-select mb-4"
        @update:model-value="emit('update:modelValue', String($event))"
    >
        <template #item="{ props: option, item }">
            <v-list-item v-bind="option">
                <template #title>
                    <span :title="item.value || undefined">{{ item.title }}</span>
                </template>
            </v-list-item>
        </template>
    </component>
</template>

<style scoped>
.variant-select {
    max-width: 420px;
}
</style>
