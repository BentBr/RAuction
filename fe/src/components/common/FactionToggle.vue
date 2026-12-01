<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import type { Faction } from '@/api/types'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'

import FactionChip from './FactionChip.vue'

/**
 * Choose one of the three auction houses of a ruleset; a house the ruleset does not have is disabled
 * and says why. With `allLabel` an extra first button stands for every house (`faction` is `null`
 * then) and emits `chooseAll`.
 */
const props = defineProps<{
    faction: Faction | null
    available: readonly Faction[]
    label: string
    allLabel?: string
}>()
const emit = defineEmits<{ choose: [faction: Faction]; chooseAll: [] }>()
const ALL = 'all'
const { t } = useI18n()
const factionLabel = useFactionLabel()

/** The cities of a house; a house the ruleset does not have says so, also for a disabled button. */
function houseHint(faction: Faction): string {
    return props.available.includes(faction) ? factionLabel.cities(faction) : t('faction.noHouse')
}
function choose(next: Faction | typeof ALL | null): void {
    if (next === ALL) emit('chooseAll')
    else if (next !== null) emit('choose', next)
}
</script>

<template>
    <v-btn-toggle
        :model-value="faction ?? (allLabel === undefined ? null : ALL)"
        mandatory
        density="compact"
        class="faction-toggle"
        :aria-label="label"
        @update:model-value="choose"
    >
        <v-btn v-if="allLabel !== undefined" :value="ALL">{{ allLabel }}</v-btn>
        <v-btn
            v-for="f in FACTIONS"
            :key="f"
            :value="f"
            :disabled="!available.includes(f)"
            :aria-label="`${factionLabel.name(f)}: ${houseHint(f)}`"
        >
            <FactionChip :faction="f" decorative />
            <v-tooltip activator="parent" location="bottom" :text="houseHint(f)" />
        </v-btn>
    </v-btn-toggle>
</template>

<style scoped>
/* A disabled house still shows why on hover. */
.faction-toggle :deep(.v-btn--disabled) {
    pointer-events: auto;
    cursor: not-allowed;
}
</style>
