<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { DealRejection } from '@/api/dealRejection'
import DigitsField from '@/components/common/DigitsField.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { DEAL_FIELD_SPECS, DEAL_FIELDS, hasDealSettings, MAX_FIELD_LENGTH } from '@/utils/dealSettings'

/**
 * The optional thresholds of the suggested buys; open when any is set and while a setting is wrong
 * (here, or according to the server's answer in `rejection`). An empty field uses the server default.
 * A setting the server rejected shows a neutral text at that field when its value is inside the
 * range (a value outside it already shows the range, and is not sent); the server's text is for a rejection
 * that names no setting of this panel.
 */
const props = defineProps<{ rejection: DealRejection | null }>()
const { t } = useI18n()
const { settings, errors, setField, resetSettings } = useDealFilters()

const chosen = ref<string[]>(hasDealSettings(settings.value) ? ['settings'] : [])
const forcedOpen = computed(() => Object.keys(errors.value).length > 0 || props.rejection !== null)
const open = computed({
    get: () => (forcedOpen.value ? ['settings'] : chosen.value),
    set: (next: string[]) => {
        chosen.value = next
    },
})
const fields = computed(() =>
    DEAL_FIELDS.map((field) => {
        const kind = errors.value[field]
        const { min, max } = DEAL_FIELD_SPECS[field]
        const rejected = props.rejection !== null && 'field' in props.rejection && props.rejection.field === field
        return {
            field,
            error:
                kind === 'range'
                    ? [t('deals.settings.rangeError', { min, max })]
                    : kind === 'order'
                      ? [t('deals.settings.orderError')]
                      : rejected
                        ? [t('deals.settings.rejectedValue')]
                        : [],
        }
    }),
)
</script>

<template>
    <v-expansion-panels v-model="open" variant="accordion" class="mb-3">
        <v-expansion-panel value="settings" :title="t('deals.settings.title')">
            <v-expansion-panel-text eager>
                <div class="deal-settings">
                    <DigitsField
                        v-for="{ field, error } in fields"
                        :key="field"
                        :model-value="settings[field]"
                        :label="t(`deals.settings.${field}`)"
                        :placeholder="t('deals.settings.placeholder')"
                        :error-messages="error"
                        :max-length="MAX_FIELD_LENGTH"
                        persistent-placeholder
                        density="compact"
                        variant="outlined"
                        hide-details="auto"
                        @update:model-value="setField(field, $event)"
                    />
                    <v-alert
                        v-if="rejection !== null && 'text' in rejection"
                        type="error"
                        density="compact"
                        class="deal-settings__server"
                        :text="rejection.text"
                    />
                    <v-btn variant="text" :disabled="!hasDealSettings(settings)" @click="resetSettings()">
                        {{ t('deals.settings.reset') }}
                    </v-btn>
                </div>
            </v-expansion-panel-text>
        </v-expansion-panel>
    </v-expansion-panels>
</template>

<style scoped>
.deal-settings__server {
    grid-column: 1 / -1;
}
.deal-settings {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 12px;
    align-items: start;
}
</style>
