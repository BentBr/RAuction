<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import FactionToggle from '@/components/common/FactionToggle.vue'
import { useCategoryOptions } from '@/composables/useCategoryOptions'
import { useDealFilters } from '@/composables/useDealFilters'
import type { DealRejection } from '@/api/dealRejection'
import type { DealThresholds } from '@/api/types'
import { FACTIONS } from '@/utils/faction'

import DealSettingsPanel from './DealSettingsPanel.vue'

/**
 * The faction and category choices and the settings of the suggested buys; `rejection` is the
 * server's complaint about a setting and `defaults` the server defaults (`null` before the first
 * response). The subclass can be chosen once a class is, and is cleared when the class changes.
 */
defineProps<{ rejection: DealRejection | null; defaults: DealThresholds | null }>()
const { t } = useI18n()
const { faction, classId, subclassId, setFaction, setCategory } = useDealFilters()
const { categories, classItems, subclassItems } = useCategoryOptions(classId)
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
        <ApiErrorAlert v-if="categories.error.value" :error="categories.error.value" @retry="categories.refetch()" />
        <div class="deal-category mb-3" role="group" :aria-label="t('deals.categoryGroup')">
            <v-select
                :model-value="classId"
                :items="classItems"
                :label="t('deals.class')"
                :loading="categories.isPending.value"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @update:model-value="setCategory({ classId: $event })"
            />
            <v-select
                :model-value="subclassId"
                :items="subclassItems"
                :label="t('deals.subclass')"
                :disabled="classId === null"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @update:model-value="setCategory({ subclassId: $event })"
            />
        </div>
        <DealSettingsPanel :rejection="rejection" :defaults="defaults" />
    </div>
</template>

<style scoped>
.deal-category {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 20rem));
    gap: 12px 16px;
}
/* Phone: one column. */
@media (max-width: 599px) {
    .deal-category {
        grid-template-columns: minmax(0, 1fr);
    }
}
</style>
