<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

/** Choose a variant of the item; the plain item reads "Standard". Shown by the page only when there is more than one. */
const props = defineProps<{ variants: readonly string[]; modelValue: string }>()
const emit = defineEmits<{ 'update:modelValue': [variant: string] }>()
const { t } = useI18n()

const items = computed(() =>
    props.variants.map((variant) => ({ title: variant === '' ? t('item.standard') : variant, value: variant })),
)
</script>

<template>
    <v-select
        :model-value="modelValue"
        :items="items"
        :label="t('item.variant')"
        density="compact"
        variant="outlined"
        hide-details
        class="variant-select mb-4"
        @update:model-value="emit('update:modelValue', String($event))"
    />
</template>

<style scoped>
.variant-select {
    max-width: 420px;
}
</style>
