<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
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
 * Enter and when the input goes away; an amount equal to the current one is not reported. The
 * three fields form a group named like the field; the visible label belongs to the first field and
 * a message is tied to every field (`aria-invalid`, `aria-describedby`).
 */
const props = defineProps<{
    modelValue: number | null
    label: string
    /** The name the three fields carry for assistive technology, when the visible label is shorter. */
    ariaLabel?: string
    errorMessages?: readonly string[]
}>()
const emit = defineEmits<{ 'update:modelValue': [value: number | null] }>()
const { t } = useI18n()
const firstId = useId()
const errorId = useId()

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

const focused = ref(false)
const root = ref<HTMLElement | null>(null)
const filled = computed(() => UNITS.some((unit) => fields.value[unit] !== ''))

/** Focus moving between the gold, silver and copper fields is not leaving the input. */
function leave(event: FocusEvent): void {
    const next = event.relatedTarget
    if (next instanceof Node && event.currentTarget instanceof Node && event.currentTarget.contains(next)) return
    focused.value = false
    flush()
}

function update(unit: MoneyUnit, event: Event): void {
    const raw = event.target instanceof HTMLInputElement ? event.target.value : ''
    fields.value = { ...fields.value, [unit]: raw.trim() }
    schedule()
}

/** A click on the box (its label or padding) puts the cursor in the first field, as in a text field. */
function focusFirst(event: MouseEvent): void {
    if (event.target instanceof HTMLInputElement) return
    root.value?.querySelector('input')?.focus()
}
</script>

<template>
    <fieldset
        ref="root"
        class="copper-input"
        role="group"
        :aria-label="ariaLabel ?? label"
        @focusin="focused = true"
        @focusout="leave"
        @keydown.enter="flush"
    >
        <v-input density="compact" hide-details>
            <v-field
                :id="firstId"
                :label="label"
                variant="outlined"
                density="compact"
                :dirty="filled"
                :focused="focused"
                :error="messages.length > 0"
                @click="focusFirst"
            >
                <template #default="{ props: fieldProps }">
                    <div :class="fieldProps.class" class="copper-input__fields">
                        <label
                            v-for="unit in UNITS"
                            :key="unit"
                            class="copper-input__unit"
                            :class="`copper-input__unit--${unit}`"
                        >
                            <input
                                :id="unit === 'gold' ? firstId : undefined"
                                :value="fields[unit]"
                                :aria-label="`${ariaLabel ?? label}: ${t(`copperInput.${unit}`)}`"
                                :maxlength="MAX_LENGTH[unit]"
                                :aria-invalid="messages.length > 0 ? 'true' : undefined"
                                :aria-describedby="messages.length > 0 ? errorId : undefined"
                                inputmode="numeric"
                                placeholder="0"
                                class="copper-input__input"
                                :style="{ width: `${Math.max(fields[unit].length, 1) + 1}ch` }"
                                @input="update(unit, $event)"
                            />
                            <span class="copper-input__suffix" :class="`copper-input__suffix--${unit}`">{{
                                t(`money.${unit}`)
                            }}</span>
                        </label>
                    </div>
                </template>
            </v-field>
        </v-input>
        <div v-if="messages.length > 0" :id="errorId" aria-live="polite">
            <p v-for="message in messages" :key="message" class="text-caption text-error mt-1">
                {{ message }}
            </p>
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
    display: flex;
    align-items: center;
    gap: 8px;
    /* The label sits in the box until a field has a value or the focus. */
    opacity: 0;
    transition: opacity 0.15s;
}
.v-field--active .copper-input__fields {
    opacity: 1;
}
.copper-input__unit {
    display: flex;
    align-items: baseline;
    gap: 1px;
    min-width: 0;
}
.copper-input__input {
    min-width: 2ch;
    max-width: 100%;
    padding: 0;
    text-align: right;
    outline: none;
    color: inherit;
}
.copper-input__input::placeholder {
    color: rgb(var(--v-theme-on-surface));
    opacity: 0.38;
}
.copper-input__suffix {
    font-size: 0.85em;
}
.copper-input__suffix--gold {
    color: rgb(var(--v-theme-money-gold));
}
.copper-input__suffix--silver {
    color: rgb(var(--v-theme-money-silver));
}
.copper-input__suffix--copper {
    color: rgb(var(--v-theme-money-copper));
}
</style>
