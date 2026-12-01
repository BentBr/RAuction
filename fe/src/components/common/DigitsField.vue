<script setup lang="ts">
import { nextTick } from 'vue'

import { useRouteKey } from '@/composables/useRouteKey'
import { useDebouncedText } from '@/composables/useDebouncedText'
import { sanitizeDigits } from '@/utils/digits'

/**
 * A text field for a whole number as text. Anything but digits is dropped on the spot (also from the
 * visible input), and a number above `max` is shown as `max`. The value is reported after the user
 * stopped typing, on blur and on Enter, so a URL bound to it does not change, nor a request go
 * out, on every keystroke. The value follows `modelValue`.
 */
const props = defineProps<{ modelValue: string; maxLength: number; max?: number }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const { text, flush } = useDebouncedText(
    () => props.modelValue,
    (value) => {
        emit('update:modelValue', value)
    },
    (typed) => sanitizeDigits(typed, props.maxLength, props.max),
    300,
    useRouteKey(),
)

function onInput(raw: string | null): void {
    text.value = sanitizeDigits(raw, props.maxLength, props.max)
}

// The model does not change when only a rejected character was typed, so the input is put back by hand.
function restore(event: Event): void {
    const input = event.target
    if (!(input instanceof HTMLInputElement)) return
    void nextTick(() => {
        if (input.value !== text.value) input.value = text.value
    })
}
</script>

<template>
    <v-text-field
        :model-value="text"
        inputmode="numeric"
        :maxlength="maxLength"
        @update:model-value="onInput"
        @input="restore"
        @blur="flush"
        @keydown.enter="flush"
    />
</template>
