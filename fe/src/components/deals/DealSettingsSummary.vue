<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useMoneyText } from '@/composables/useMoneyText'
import { DEAL_AMOUNT_FIELDS, type DealDefaults, type DealSettings, effectiveDealSettings } from '@/utils/dealSettings'

/**
 * One line with the settings in effect (the shown defaults and the values the user set; limits
 * only once set, amounts as money), for the collapsed settings panel; a value the user set is
 * emphasised.
 */
const props = defineProps<{ settings: DealSettings; defaults: DealDefaults | null }>()
const { t } = useI18n()
const moneyText = useMoneyText()
const parts = computed(() =>
    effectiveDealSettings(props.settings, props.defaults).map(({ field, value, set }) => ({
        field,
        set,
        text: DEAL_AMOUNT_FIELDS.some((amount) => amount === field)
            ? t(`deals.summary.${field}`, { value: moneyText(Number(value)) })
            : t(`deals.summary.${field}`, { value }, Number(value)),
    })),
)
</script>

<template>
    <span class="deal-summary text-body-2 text-medium-emphasis">
        <template v-for="(part, index) in parts" :key="part.field">
            <template v-if="index > 0">{{ t('common.separator') }}</template><strong
                v-if="part.set"
                class="deal-summary__set text-high-emphasis"
                >{{ part.text }}</strong
            ><template v-else>{{ part.text }}</template>
        </template>
    </span>
</template>
