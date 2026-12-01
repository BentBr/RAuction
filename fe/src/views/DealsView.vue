<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { ApiError } from '@/api/errors'
import { useRulesetDeals } from '@/api/hooks/rulesetDeals'
import { toDealQuery } from '@/api/dealQuery'
import QueryState from '@/components/common/QueryState.vue'
import DealFilters from '@/components/deals/DealFilters.vue'
import DealsTable from '@/components/deals/DealsTable.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { usePagination } from '@/composables/usePagination'
import { useRulesetStore } from '@/stores/ruleset'

const { t } = useI18n()
const store = useRulesetStore()
const { faction, settings } = useDealFilters()
const { page, size } = usePagination()

const query = computed(() => toDealQuery(faction.value, settings.value, page.value, size.value))
const deals = useRulesetDeals(() => store.rulesetKey, query)
const { data } = deals

// The server knows the limits of the settings; its message about a rejected one belongs to the settings.
const settingsError = computed(() => {
    const error = deals.error.value
    return error instanceof ApiError && error.status === 400 ? error.message : null
})
const invalidSettings = computed(() => query.value === null)
</script>

<template>
    <section>
        <h1 class="text-h6">{{ t('deals.title') }}</h1>
        <p class="text-body-2 text-medium-emphasis mb-3">{{ t('deals.intro') }}</p>
        <v-alert v-if="store.rulesetKey === null" type="info" :text="t('ruleset.select')" />
        <template v-else>
            <DealFilters :server-error="settingsError" />
            <v-alert v-if="invalidSettings" type="warning" density="compact" :text="t('deals.fixSettings')" />
            <QueryState
                v-else-if="settingsError === null"
                :error="deals.error.value"
                :pending="deals.isPending.value && query !== null"
                :fetching="deals.isFetching.value"
                :has-data="data !== undefined"
                :empty="data !== undefined && data.items.length === 0 && data.meta.total === 0"
                :empty-text="t('deals.empty')"
                @retry="deals.refetch()"
            >
                <DealsTable :deals="data?.items ?? []" :total="data?.meta.total ?? 0" />
            </QueryState>
        </template>
    </section>
</template>
