<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { DealRejection } from '@/api/dealRejection'
import type { DealThresholds } from '@/api/types'
import CopperInput from '@/components/common/CopperInput.vue'
import DigitsField from '@/components/common/DigitsField.vue'
import FilterGroup from '@/components/common/FilterGroup.vue'
import DealSettingsSummary from './DealSettingsSummary.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { formatCount } from '@/utils/number'
import { readStorage, writeStorage } from '@/utils/safeStorage'
import {
    type DealAmountField,
    type DealField,
    type DealFieldError,
    DEAL_FIELD_SPECS,
    DEAL_NUMBER_FIELDS,
    defaultText,
    fieldValue,
    hasDealSettings,
    MAX_FIELD_LENGTH,
} from '@/utils/dealSettings'

/**
 * The optional thresholds of the suggested buys. Open by default so the defaults are visible; the
 * user can collapse it (remembered in this browser), and it opens again while a setting is wrong
 * (here, or according to the server's answer in `rejection`). Collapsed, its header sums up the
 * values in effect. An empty field uses the server default, which its placeholder shows once
 * `defaults` is known. A setting the server rejected shows a neutral text at that field when its
 * value is inside the range (a value outside it already shows the range, and is not sent); the
 * server's text is for a rejection that names no setting of this panel.
 */
const props = defineProps<{ rejection: DealRejection | null; defaults: DealThresholds | null }>()
const COLLAPSED_KEY = 'rauction.dealSettingsCollapsed'
const { t } = useI18n()
const { settings, errors, setField, setAmount, resetSettings } = useDealFilters(() => props.defaults)

const collapsed = ref(readStorage(COLLAPSED_KEY) === 'true')
const forcedOpen = computed(() => Object.keys(errors.value).length > 0 || props.rejection !== null)
const open = computed({
    get: () => (forcedOpen.value || !collapsed.value ? ['settings'] : []),
    set: (next: unknown) => {
        // While a wrong setting keeps the panel open, a click is not a choice to collapse it.
        if (forcedOpen.value) return
        // Without `multiple` the panels report the open value itself, not a list.
        collapsed.value = !(next === 'settings' || (Array.isArray(next) && next.includes('settings')))
        writeStorage(COLLAPSED_KEY, String(collapsed.value))
    },
})

/** The explanation of a days field that contradicts the other one's server default. */
function orderText(kind: DealFieldError): string {
    switch (kind) {
        case 'range':
            return ''
        case 'belowMinSold':
            return t('deals.settings.belowMinSold')
        case 'priceOrder':
            return t('deals.settings.priceOrder')
        case 'order':
            return t('deals.settings.orderError')
        case 'overDefaultWindow':
            return t(
                'deals.settings.overDefaultWindow',
                { days: props.defaults?.window_days ?? '' },
                props.defaults?.window_days ?? 0,
            )
        case 'underDefaultMinDays':
            return t(
                'deals.settings.underDefaultMinDays',
                { days: props.defaults?.min_days ?? '' },
                props.defaults?.min_days ?? 0,
            )
    }
}

/** The hint of an empty field: the server default, or "no limit" for a field without one. */
function placeholder(field: DealField): string {
    if (field === 'maxSold') return t('deals.settings.noLimit')
    return props.defaults === null
        ? t('deals.settings.placeholder')
        : t('deals.settings.placeholderValue', { value: defaultText(field, props.defaults) })
}

/** The messages of a field: the range, what contradicts the other fields, or the server's rejection. */
function errorsOf(field: DealField): string[] {
    const kind = errors.value[field]
    const { min, max } = DEAL_FIELD_SPECS[field]
    const rejected = props.rejection !== null && 'field' in props.rejection && props.rejection.field === field
    if (kind === 'range') return [t('deals.settings.rangeError', { min, max })]
    if (kind !== undefined) return [orderText(kind)]
    return rejected ? [t('deals.settings.rejectedValue')] : []
}

/**
 * What a field's name alone does not tell: the discount is measured after the auction house cut, and
 * the look-back days set two figures at once.
 */
const FIELD_HINTS: Partial<Record<DealField, string>> = {
    minDiscount: 'deals.settings.minDiscountHint',
    windowDays: 'deals.settings.windowDaysHint',
}

const numberFields = computed(() =>
    DEAL_NUMBER_FIELDS.map((field) => {
        const hint = FIELD_HINTS[field]
        return { field, hint: hint === undefined ? undefined : t(hint), error: errorsOf(field) }
    }),
)

/** An amount field's messages; its range is in copper, which is what the amount input cannot go outside of. */
function amountErrors(field: DealAmountField): string[] {
    return errors.value[field] === 'range'
        ? [
              t('deals.settings.amountError', {
                  min: formatCount(DEAL_FIELD_SPECS[field].min),
                  max: formatCount(DEAL_FIELD_SPECS[field].max),
              }),
          ]
        : errorsOf(field)
}

/** The copper an amount field holds (nothing for unset or unusable text, which shows its error). */
const amountOf = (field: DealAmountField): number | null => fieldValue(settings.value, field)
</script>

<template>
    <v-expansion-panels v-model="open" variant="accordion" class="mb-3">
        <v-expansion-panel value="settings">
            <v-expansion-panel-title>
                <span class="deal-settings__title">{{ t('deals.settings.title') }}</span>
                <DealSettingsSummary v-if="!open.includes('settings')" :settings="settings" :defaults="defaults" />
            </v-expansion-panel-title>
            <v-expansion-panel-text eager>
                <p class="text-body-2 text-medium-emphasis mb-3">{{ t('deals.settings.defaultsHint') }}</p>
                <div class="deal-settings">
                    <DigitsField
                        v-for="{ field, hint, error } in numberFields"
                        :key="field"
                        :model-value="settings[field]"
                        :label="t(`deals.settings.${field}`)"
                        :placeholder="placeholder(field)"
                        :error-messages="error"
                        :hint="hint"
                        :persistent-hint="hint !== undefined"
                        :max-length="MAX_FIELD_LENGTH"
                        persistent-placeholder
                        density="compact"
                        variant="outlined"
                        hide-details="auto"
                        @update:model-value="setField(field, $event)"
                    />
                    <FilterGroup :label="t('deals.settings.priceGroup')" label-hidden class="deal-settings__price">
                        <CopperInput
                            :model-value="amountOf('priceMin')"
                            :label="t('deals.settings.priceFrom')"
                            :aria-label="t('deals.settings.priceMin')"
                            :error-messages="amountErrors('priceMin')"
                            @update:model-value="setAmount('priceMin', $event)"
                        />
                        <CopperInput
                            :model-value="amountOf('priceMax')"
                            :label="t('deals.settings.priceTo')"
                            :aria-label="t('deals.settings.priceMax')"
                            :error-messages="amountErrors('priceMax')"
                            @update:model-value="setAmount('priceMax', $event)"
                        />
                    </FilterGroup>
                    <CopperInput
                        :model-value="amountOf('maxCost')"
                        :label="t('deals.settings.maxCost')"
                        :error-messages="amountErrors('maxCost')"
                        @update:model-value="setAmount('maxCost', $event)"
                    />
                    <v-alert
                        v-if="rejection !== null && 'text' in rejection"
                        type="error"
                        density="compact"
                        class="deal-settings__server"
                        :text="rejection.text"
                    />
                    <v-btn
                        variant="text"
                        class="deal-settings__reset"
                        :disabled="!hasDealSettings(settings)"
                        @click="resetSettings()"
                    >
                        {{ t('deals.settings.reset') }}
                    </v-btn>
                </div>
            </v-expansion-panel-text>
        </v-expansion-panel>
    </v-expansion-panels>
</template>

<style scoped>
.deal-settings__title {
    margin-inline-end: 16px;
}
.deal-settings {
    --deal-settings-gap: 12px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: var(--deal-settings-gap);
    align-items: start;
}
/* A hint or an error under a field may wrap in a narrow column: a readable line height, and the row grows with it. */
.deal-settings :deep(.v-messages__message) {
    line-height: 1.4;
}
.deal-settings__server {
    grid-column: 1 / -1;
}
/* The two price fields take a column each: the group's inner gap is the grid's, so they stay on its column lines. */
.deal-settings__price {
    grid-column: span 2;
    --filter-group-gap: var(--deal-settings-gap);
}
/* The last column of the row, as high as a compact field so that it shares the fields' vertical centre. */
.deal-settings__reset {
    grid-column: -2 / -1;
    justify-self: end;
    height: 40px;
}
@media (max-width: 599px) {
    .deal-settings__price {
        grid-column: auto;
    }
    .deal-settings__price :deep(.filter-group__fields) {
        grid-template-columns: minmax(0, 1fr);
    }
    .deal-settings__reset {
        justify-self: stretch;
    }
}
</style>
