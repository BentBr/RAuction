<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRulesets } from '@/api/hooks/rulesets'
import { hasListings } from '@/api/rulesetListings'
import { useActiveRuleset } from '@/composables/useActiveRuleset'
import { useRulesetStore } from '@/stores/ruleset'

import ApiErrorAlert from './ApiErrorAlert.vue'

/**
 * Shows the page once a ruleset is selected and the address names it. Until then it says why there
 * is none: the ruleset list is still loading, it failed (with a retry that loads it again), no
 * ruleset has data yet, or the user only has to pick one. It also says when the ruleset a link
 * named is not available (the app shell keeps the address and the selection in step).
 */
const { t } = useI18n()
const store = useRulesetStore()
const activeRuleset = useActiveRuleset()
const { data, error, isPending, refetch } = useRulesets()
const replacedByName = computed(
    () => data.value?.find((ruleset) => ruleset.key === store.replacedBy)?.name ?? store.replacedBy ?? '',
)
const selectable = computed(() => (data.value ?? []).some(hasListings))
</script>

<template>
    <v-alert v-if="store.replacedBy !== null" type="info" closable class="mb-3" @click:close="store.replacedBy = null">
        {{ t('ruleset.linkUnavailable', { name: replacedByName }) }}
    </v-alert>
    <slot v-if="activeRuleset !== null" />
    <ApiErrorAlert v-else-if="error && data === undefined" :error="error" @retry="refetch()" />
    <v-progress-linear v-else-if="isPending || store.rulesetKey !== null" indeterminate height="2" color="primary" />
    <v-alert v-else-if="!selectable" type="info" :text="t('ruleset.noneYet')" />
    <v-alert v-else type="info" :text="t('ruleset.select')" />
</template>
