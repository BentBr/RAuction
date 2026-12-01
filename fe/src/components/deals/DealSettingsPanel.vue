<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { DealRejection } from '@/api/dealRejection'
import type { DealThresholds } from '@/api/types'
import DigitsField from '@/components/common/DigitsField.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import {
    type DealField,
    type DealFieldError,
    DEAL_FIELD_SPECS,
    DEAL_FIELDS,
    defaultText,
    hasDealSettings,
    MAX_FIELD_LENGTH,
} from '@/utils/dealSettings'

/**
 * The optional thresholds of the suggested buys; open when any is set and while a setting is
 * wrong (here, or according to the server's answer in `rejection`). An empty field uses the
 * server default, which its placeholder shows once `defaults` is known. A setting the server
 * rejected shows a neutral text at that field when its value is inside the range (a value outside
 * it already shows the range, and is not sent); the server's text is for a rejection that names no
 * setting of this panel.
 */
const props = defineProps<{ rejection: DealRejection | null; defaults: DealThresholds | null }>()
const { t } = useI18n()
const { settings, errors, setField, resetSettings } = useDealFilters(() => props.defaults)

const chosen = ref<string[]>(hasDealSettings(settings.value) ? ['settings'] : [])
const forcedOpen = computed(() => Object.keys(errors.value).length > 0 || props.rejection !== null)
const open = computed({
    get: () => (forcedOpen.value ? ['settings'] : chosen.value),
    set: (next: string[]) => {
        chosen.value = next
    },
})

/** The explanation of a days field that contradicts the other one's server default. */
function orderText(kind: DealFieldError): string {
    switch (kind) {
        case 'range':
            return ''
        case 'order':
            return t('deals.settings.orderError')
        case 'overDefaultWindow':
            return t('deals.settings.overDefaultWindow', { days: props.defaults?.window_days ?? '' })
        case 'underDefaultMinDays':
            return t('deals.settings.underDefaultMinDays', { days: props.defaults?.min_days ?? '' })
    }
}

const placeholder = (field: DealField): string =>
    props.defaults === null
        ? t('deals.settings.placeholder')
        : t('deals.settings.placeholderValue', { value: defaultText(field, props.defaults) })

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
                    : kind !== undefined
                      ? [orderText(kind)]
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
                <p class="text-body-2 text-medium-emphasis mb-3">{{ t('deals.settings.defaultsHint') }}</p>
                <div class="deal-settings">
                    <DigitsField
                        v-for="{ field, error } in fields"
                        :key="field"
                        :model-value="settings[field]"
                        :label="t(`deals.settings.${field}`)"
                        :placeholder="placeholder(field)"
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
