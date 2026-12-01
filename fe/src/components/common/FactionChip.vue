<script setup lang="ts">
import type { Faction } from '@/api/types'
import { useFactionLabel } from '@/composables/useFactionLabel'

/**
 * A faction's auction house name in the faction colour. On its own the cities show as tooltip and
 * accessible label; inside a control (`decorative`) the control carries both, so the chip adds neither.
 */
const props = defineProps<{ faction: Faction; decorative?: boolean }>()
const label = useFactionLabel()
</script>

<template>
    <v-chip
        :color="`faction-${props.faction}`"
        :aria-label="props.decorative ? undefined : `${label.name(props.faction)}: ${label.cities(props.faction)}`"
    >
        {{ label.name(props.faction) }}
        <v-tooltip v-if="!props.decorative" activator="parent" location="bottom" :text="label.cities(props.faction)" />
    </v-chip>
</template>
