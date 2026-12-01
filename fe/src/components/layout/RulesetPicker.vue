<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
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

// The field's name includes the chosen ruleset, so it reads "Ruleset: PvP" and not only "Ruleset".
const nameId = useId()
const accessibleName = computed(() => {
    const chosen = (rulesets.value ?? []).find((ruleset) => ruleset.key === store.rulesetKey)
    return chosen === undefined ? t('ruleset.label') : t('ruleset.labelWithName', { name: chosen.name })
})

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
    <div class="ruleset-picker">
        <span :id="nameId" class="visually-hidden">{{ accessibleName }}</span>
        <v-select
            class="ruleset-picker__field"
            :label="t('ruleset.label')"
            :aria-labelledby="nameId"
            density="compact"
            :items="items"
            :model-value="store.rulesetKey"
            :loading="isPending"
            :no-data-text="t('ruleset.none')"
            :error-messages="errorMessages"
            hide-details="auto"
            @update:model-value="choose"
        />
    </div>
</template>

<style scoped>
.ruleset-picker__field {
    /* Room above the field for its label, which sits on the top border. */
    --v-input-control-height: 36px;
    margin-top: 8px;
}
</style>
