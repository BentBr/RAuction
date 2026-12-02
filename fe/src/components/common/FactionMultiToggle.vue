<script setup lang="ts">
import { mdiCheck } from '@mdi/js'

import type { Faction } from '@/api/types'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'

/**
 * Choose any of the three auction houses, at least one. Each house is a toggle button in its
 * faction colour (`aria-pressed`); the last selected one stays on (`aria-disabled`, still
 * focusable) and the selection is reported in the fixed house order.
 */
const props = defineProps<{ modelValue: readonly Faction[]; label: string }>()
const emit = defineEmits<{ 'update:modelValue': [selected: Faction[]] }>()
const factionLabel = useFactionLabel()

function toggle(faction: Faction): void {
    const on = props.modelValue.includes(faction)
    if (on && props.modelValue.length === 1) return
    emit(
        'update:modelValue',
        FACTIONS.filter((candidate) => (candidate === faction ? !on : props.modelValue.includes(candidate))),
    )
}
const isLast = (faction: Faction): boolean => props.modelValue.length === 1 && props.modelValue.includes(faction)
</script>

<template>
    <div role="group" :aria-label="label" class="faction-multi">
        <button
            v-for="faction in FACTIONS"
            :key="faction"
            type="button"
            class="faction-multi__button"
            :class="`faction-multi__button--${faction}`"
            :aria-pressed="modelValue.includes(faction)"
            :aria-disabled="isLast(faction) ? 'true' : undefined"
            :title="factionLabel.cities(faction)"
            @click="toggle(faction)"
        >
            <v-icon v-if="modelValue.includes(faction)" :icon="mdiCheck" size="small" />
            {{ factionLabel.name(faction) }}
        </button>
    </div>
</template>

<style scoped>
.faction-multi {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
}
.faction-multi__button {
    --faction: var(--v-theme-faction-alliance);
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 40px;
    padding: 0 14px;
    font: inherit;
    cursor: pointer;
    color: rgb(var(--faction));
    background: transparent;
    border: 1px solid rgb(var(--faction));
    border-radius: 16px;
}
.faction-multi__button--horde {
    --faction: var(--v-theme-faction-horde);
}
.faction-multi__button--neutral {
    --faction: var(--v-theme-faction-neutral);
}
.faction-multi__button[aria-pressed='true'] {
    background: rgba(var(--faction), 0.12);
    font-weight: 600;
}
.faction-multi__button[aria-disabled='true'] {
    cursor: default;
}
.faction-multi__button:focus-visible {
    outline: 2px solid rgb(var(--faction));
    outline-offset: 2px;
}
</style>
