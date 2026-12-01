<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import FactionToggle from '@/components/common/FactionToggle.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import type { DealRejection } from '@/api/dealRejection'
import type { DealThresholds } from '@/api/types'
import { FACTIONS } from '@/utils/faction'

import DealSettingsPanel from './DealSettingsPanel.vue'

/**
 * The faction choice and the settings of the suggested buys; `rejection` is the server's complaint
 * about a setting and `defaults` the server defaults (`null` before the first response).
 */
defineProps<{ rejection: DealRejection | null; defaults: DealThresholds | null }>()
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
        <DealSettingsPanel :rejection="rejection" :defaults="defaults" />
    </div>
</template>
