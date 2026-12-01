<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRulesets } from '@/api/hooks/rulesets'
import { hasListings } from '@/api/rulesetListings'
import { useRulesetStore } from '@/stores/ruleset'

import ApiErrorAlert from './ApiErrorAlert.vue'

/**
 * Shows the page once a ruleset is selected. Until then it says why there is none: the ruleset list
 * is still loading, it failed (with a retry that loads it again), no ruleset has data yet, or the
 * user only has to pick one.
 */
const { t } = useI18n()
const store = useRulesetStore()
const { data, error, isPending, refetch } = useRulesets()
const selectable = computed(() => (data.value ?? []).some(hasListings))
</script>

<template>
    <slot v-if="store.rulesetKey !== null" />
    <ApiErrorAlert v-else-if="error && data === undefined" :error="error" @retry="refetch()" />
    <v-progress-linear v-else-if="isPending" indeterminate height="2" color="primary" />
    <v-alert v-else-if="!selectable" type="info" :text="t('ruleset.noneYet')" />
    <v-alert v-else type="info" :text="t('ruleset.select')" />
</template>
