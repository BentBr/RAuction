<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessageKey } from '@/api/errors'
import { useRulesets } from '@/api/hooks/rulesets'
import { useRulesetChoice } from '@/composables/useRulesetChoice'
import { useRulesetStore } from '@/stores/ruleset'
import { formatCount } from '@/utils/number'
import { hasListings, totalListings } from '@/api/rulesetListings'

const { t } = useI18n()
const store = useRulesetStore()
const chooseRuleset = useRulesetChoice()
const { data: rulesets, error, isPending } = useRulesets()

// Only a loaded list can say which selection is valid: while it loads, or when it failed, the
// stored choice stays untouched.
watch(
    rulesets,
    (list) => {
        if (list !== undefined) store.reconcile(list)
    },
    { immediate: true },
)

// A ruleset without listings in any of its houses is kept in the database but not offered.
const items = computed(() =>
    (rulesets.value ?? []).filter(hasListings).map((ruleset) => ({
        value: ruleset.key,
        title: ruleset.name,
        props: { subtitle: t('ruleset.listings', { count: formatCount(totalListings(ruleset)) }) },
    })),
)
</script>

<template>
    <v-select
        class="ruleset-picker"
        :aria-label="t('ruleset.label')"
        :placeholder="t('ruleset.label')"
        :items="items"
        :model-value="store.rulesetKey"
        :loading="isPending"
        :no-data-text="t('ruleset.none')"
        :error-messages="error ? [t(errorMessageKey(error))] : []"
        hide-details="auto"
        @update:model-value="chooseRuleset"
    />
</template>

<style scoped>
.ruleset-picker {
    max-width: 280px;
}
</style>
