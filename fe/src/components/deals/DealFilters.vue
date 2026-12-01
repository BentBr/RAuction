<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import FactionToggle from '@/components/common/FactionToggle.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { FACTIONS } from '@/utils/faction'

import DealSettingsPanel from './DealSettingsPanel.vue'

defineProps<{ serverError: string | null }>()

/** The faction choice and the settings of the suggested buys; `serverError` is the server's complaint about a setting. */
const { t } = useI18n()
const { faction, setFaction } = useDealFilters()
</script>

<template>
    <div class="mb-3">
        <FactionToggle
            :faction="faction"
            :available="FACTIONS"
            :label="t('deals.factionLabel')"
            :all-label="t('deals.all')"
            @choose="setFaction"
            @choose-all="setFaction(null)"
        />
        <p class="text-caption text-medium-emphasis mt-2 mb-3">{{ t('deals.neutralHint') }}</p>
        <DealSettingsPanel :server-error="serverError" />
    </div>
</template>
