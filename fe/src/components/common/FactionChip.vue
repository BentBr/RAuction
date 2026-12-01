<script setup lang="ts">
import type { Faction } from '@/api/types'
import { useFactionLabel } from '@/composables/useFactionLabel'

/** A faction's auction house name in the faction colour; the cities show as tooltip and accessible label. */
const props = defineProps<{ faction: Faction }>()
const label = useFactionLabel()
</script>

<template>
    <v-chip
        :color="`faction-${props.faction}`"
        :aria-label="`${label.name(props.faction)}: ${label.cities(props.faction)}`"
    >
        {{ label.name(props.faction) }}
        <v-tooltip activator="parent" location="bottom" :text="label.cities(props.faction)" />
    </v-chip>
</template>
