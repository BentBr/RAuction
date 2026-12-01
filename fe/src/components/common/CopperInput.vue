<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { formatMoney, type MoneyUnit, toCopper } from '@/utils/money'

/**
 * An amount entered as gold, silver and copper, bound as copper. Empty fields mean no amount (`null`);
 * a unit left empty counts as zero once another one is filled in.
 */
const props = defineProps<{ modelValue: number | null; label: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: number | null] }>()
const { t } = useI18n()

const UNITS: readonly MoneyUnit[] = ['gold', 'silver', 'copper']
const MAX_DIGITS = 9

type Fields = Record<MoneyUnit, string>

function split(copper: number | null): Fields {
    if (copper === null) return { gold: '', silver: '', copper: '' }
    const money = formatMoney(copper)
    return { gold: String(money.gold), silver: String(money.silver), copper: String(money.copper) }
}

function combine(values: Fields): number | null {
    if (UNITS.every((unit) => values[unit] === '')) return null
    const number = (unit: MoneyUnit): number => (values[unit] === '' ? 0 : Number(values[unit]))
    return toCopper({ gold: number('gold'), silver: number('silver'), copper: number('copper') })
}

const fields = ref<Fields>(split(props.modelValue))

// An outside change (a reset, a link) replaces what was typed; the echo of our own change does not.
watch(
    () => props.modelValue,
    (next) => {
        if (combine(fields.value) !== next) fields.value = split(next)
    },
)

function update(unit: MoneyUnit, raw: string): void {
    const digits = raw.replace(/\D/g, '').slice(0, MAX_DIGITS)
    fields.value = { ...fields.value, [unit]: digits }
    emit('update:modelValue', combine(fields.value))
}
</script>

<template>
    <fieldset class="copper-input">
        <legend class="copper-input__label text-caption text-medium-emphasis">{{ label }}</legend>
        <div class="copper-input__fields">
            <v-text-field
                v-for="unit in UNITS"
                :key="unit"
                :model-value="fields[unit]"
                :suffix="t(`money.${unit}`)"
                :aria-label="`${label}: ${t(`copperInput.${unit}`)}`"
                inputmode="numeric"
                density="compact"
                variant="outlined"
                hide-details
                @update:model-value="update(unit, $event)"
            />
        </div>
    </fieldset>
</template>

<style scoped>
.copper-input {
    border: 0;
    margin: 0;
    padding: 0;
    min-width: 0;
}
.copper-input__fields {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
}
</style>
