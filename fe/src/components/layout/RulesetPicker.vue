<script setup lang="ts">
import { computed, ref, watch } from 'vue'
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

// The selection stays as it was when the change cannot be made (the URL could not be cleared first).
const changeFailed = ref(false)
async function choose(key: string): Promise<void> {
    changeFailed.value = false
    try {
        await chooseRuleset(key)
    } catch {
        changeFailed.value = true
    }
}

// A ruleset without listings in any of its houses is kept in the database but not offered.
const errorMessages = computed(() => [
    ...(error.value ? [t(errorMessageKey(error.value))] : []),
    ...(changeFailed.value ? [t('ruleset.changeFailed')] : []),
])

const items = computed(() =>
    (rulesets.value ?? []).filter(hasListings).map((ruleset) => ({
        value: ruleset.key,
        title: ruleset.name,
        props: {
            subtitle: t('ruleset.listings', { count: formatCount(totalListings(ruleset)) }, totalListings(ruleset)),
        },
    })),
)
</script>

<template>
    <v-select
        class="ruleset-picker"
        :label="t('ruleset.label')"
        density="compact"
        :items="items"
        :model-value="store.rulesetKey"
        :loading="isPending"
        :no-data-text="t('ruleset.none')"
        :error-messages="errorMessages"
        hide-details="auto"
        @update:model-value="choose"
    />
</template>

<style scoped>
.ruleset-picker {
    min-width: 0;
    max-width: 280px;
    /* Room above the field for its label, which sits on the top border. */
    --v-input-control-height: 36px;
    margin-top: 8px;
}
.ruleset-picker :deep(.v-select__selection-text) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
</style>
