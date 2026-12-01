<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRouteKey } from '@/composables/useRouteKey'
import { useDebouncedCall } from '@/composables/useDebouncedCall'
import { useEchoGuard } from '@/composables/useEchoGuard'
import { formatMoney, type MoneyUnit, toCopper } from '@/utils/money'

/**
 * An amount entered as gold, silver and copper, bound as copper. Empty fields mean no amount
 * (`null`); a unit left empty counts as zero once another one is filled in. The amount is reported
 * after the user stopped typing. Text that is not a whole number (`1.5`, `1,5`) is not reported
 * and shows an error instead of being changed. `errorMessages` adds outside errors (a range that
 * contradicts itself). A pending amount is reported at once when focus leaves the three fields, on
 * Enter and when the input goes away; an amount equal to the current one is not reported.
 */
const props = defineProps<{ modelValue: number | null; label: string; errorMessages?: readonly string[] }>()
const emit = defineEmits<{ 'update:modelValue': [value: number | null] }>()
const { t } = useI18n()

const UNITS: readonly MoneyUnit[] = ['gold', 'silver', 'copper']
/** Silver and copper are below 100; the gold digits fit the largest amount the URL accepts (15 digits of copper). */
const MAX_LENGTH: Record<MoneyUnit, number> = { gold: 11, silver: 2, copper: 2 }

type Fields = Record<MoneyUnit, string>

/** The units of an amount; units that are zero stay empty (an amount of zero shows `0` copper). */
function split(copper: number | null): Fields {
    if (copper === null) return { gold: '', silver: '', copper: '' }
    const money = formatMoney(copper)
    const show = (unit: MoneyUnit): string => (money[unit] > 0 ? String(money[unit]) : '')
    return copper === 0
        ? { gold: '', silver: '', copper: '0' }
        : { gold: show('gold'), silver: show('silver'), copper: show('copper') }
}

const isWhole = (text: string): boolean => /^\d*$/.test(text)

function combine(values: Fields): number | null {
    if (UNITS.every((unit) => values[unit] === '')) return null
    const number = (unit: MoneyUnit): number => (values[unit] === '' ? 0 : Number(values[unit]))
    return toCopper({ gold: number('gold'), silver: number('silver'), copper: number('copper') })
}

const fields = ref<Fields>(split(props.modelValue))
const notWhole = computed(() => !UNITS.every((unit) => isWhole(fields.value[unit])))
const messages = computed(() => [
    ...(notWhole.value ? [t('copperInput.wholeNumbers')] : []),
    ...(props.errorMessages ?? []),
])

/** The last amount reported, until the model echoes it back (or the echo window ends). */
const { expectEcho, isEcho } = useEchoGuard<number | null>()

const { schedule, flush, cancel } = useDebouncedCall(
    () => {
        if (notWhole.value) return
        const amount = combine(fields.value)
        if (amount === props.modelValue) return
        expectEcho(amount)
        emit('update:modelValue', amount)
    },
    300,
    useRouteKey(),
)

// An outside change (a reset, a link, the back button) replaces what was typed and drops a pending
// report; the echo of our own report does not.
watch(
    () => props.modelValue,
    (next) => {
        if (isEcho(next)) return
        if (notWhole.value || combine(fields.value) !== next) {
            cancel()
            fields.value = split(next)
        }
    },
)

/** Focus moving between the gold, silver and copper fields is not leaving the input. */
function leave(event: FocusEvent): void {
    const next = event.relatedTarget
    if (next instanceof Node && event.currentTarget instanceof Node && event.currentTarget.contains(next)) return
    flush()
}

function update(unit: MoneyUnit, raw: string | null): void {
    fields.value = { ...fields.value, [unit]: (raw ?? '').trim() }
    schedule()
}
</script>

<template>
    <fieldset class="copper-input" @focusout="leave" @keydown.enter="flush">
        <legend class="copper-input__label text-caption text-medium-emphasis">{{ label }}</legend>
        <div class="copper-input__fields">
            <v-text-field
                v-for="unit in UNITS"
                :key="unit"
                :model-value="fields[unit]"
                :suffix="t(`money.${unit}`)"
                :aria-label="`${label}: ${t(`copperInput.${unit}`)}`"
                :maxlength="MAX_LENGTH[unit]"
                :error="messages.length > 0"
                inputmode="numeric"
                density="compact"
                variant="outlined"
                hide-details
                @update:model-value="update(unit, $event)"
            />
        </div>
        <p v-for="message in messages" :key="message" class="text-caption text-error mt-1" aria-live="polite">
            {{ message }}
        </p>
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
