<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Faction } from '@/api/types'
import { useFactionLabel } from '@/composables/useFactionLabel'
import { FACTIONS } from '@/utils/faction'

import FactionChip from './FactionChip.vue'

/**
 * Choose one of the three auction houses of a ruleset. A house the ruleset does not have is marked
 * `aria-disabled` rather than disabled: it stays focusable so its explanation (a tooltip on hover and
 * focus, and the text below the buttons for touch) is reachable, and choosing it does nothing. With `allLabel` an extra first button stands for every house (`faction` is `null`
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
const missing = computed(() => FACTIONS.filter((faction) => !props.available.includes(faction)))
const missingNames = computed(() => missing.value.map((faction) => factionLabel.name(faction)).join(', '))

function choose(next: Faction | typeof ALL | null): void {
    if (next === ALL) emit('chooseAll')
    else if (next !== null && props.available.includes(next)) emit('choose', next)
}
</script>

<template>
    <div class="faction-toggle-group">
        <v-btn-toggle
            :model-value="faction ?? (allLabel === undefined ? null : ALL)"
            mandatory
            density="compact"
            class="faction-toggle"
            role="group"
            :aria-label="label"
            @update:model-value="choose"
        >
            <v-btn v-if="allLabel !== undefined" :value="ALL">{{ allLabel }}</v-btn>
            <v-btn
                v-for="f in FACTIONS"
                :key="f"
                :value="f"
                :class="{ 'faction-toggle__missing': !available.includes(f) }"
                :aria-disabled="available.includes(f) ? undefined : 'true'"
                :aria-label="`${factionLabel.name(f)}: ${houseHint(f)}`"
            >
                <FactionChip :faction="f" decorative />
                <v-tooltip activator="parent" location="bottom" :text="houseHint(f)" />
            </v-btn>
        </v-btn-toggle>
        <p v-if="missing.length > 0" class="faction-toggle__note text-caption text-medium-emphasis mt-1">
            {{ t('faction.noHouseFor', { names: missingNames }) }}
        </p>
    </div>
</template>

<style scoped>
.faction-toggle :deep(.faction-toggle__missing) {
    opacity: var(--v-disabled-opacity);
    cursor: not-allowed;
}
</style>
