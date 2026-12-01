<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { DealThresholds } from '@/api/types'
import { useRulesetDeals } from '@/api/hooks/rulesetDeals'
import { toDealQuery } from '@/api/dealQuery'
import { dealRejection } from '@/api/dealRejection'
import QueryState from '@/components/common/QueryState.vue'
import RulesetGate from '@/components/common/RulesetGate.vue'
import DealFilters from '@/components/deals/DealFilters.vue'
import DealsTable from '@/components/deals/DealsTable.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { usePagination } from '@/composables/usePagination'
import { useActiveRuleset } from '@/composables/useActiveRuleset'

const { t } = useI18n()
const activeRuleset = useActiveRuleset()
const { page, size } = usePagination()

// The server defaults come with every response and do not depend on the selection, so the last
// ones stay while another selection loads; before the first response there are none.
const defaults = ref<DealThresholds | null>(null)
const { faction, settings } = useDealFilters(defaults)

const query = computed(() => toDealQuery(faction.value, settings.value, page.value, size.value, defaults.value))
const deals = useRulesetDeals(activeRuleset, query)
const { data } = deals
watch(
    () => data.value?.settings.defaults,
    (latest) => {
        if (latest !== undefined) defaults.value = latest
    },
    { immediate: true },
)

// The server knows the limits of the settings; its complaint about one belongs to that setting.
const rejection = computed(() => dealRejection(deals.error.value))
const invalidSettings = computed(() => query.value === null)
</script>

<template>
    <section>
        <h1 class="text-h6">{{ t('deals.title') }}</h1>
        <p class="text-body-2 text-medium-emphasis mb-3">{{ t('deals.intro') }}</p>
        <RulesetGate>
            <DealFilters :rejection="rejection" :defaults="defaults" />
            <v-alert v-if="invalidSettings" type="warning" density="compact" :text="t('deals.fixSettings')" />
            <QueryState
                v-else-if="rejection === null"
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
        </RulesetGate>
    </section>
</template>
