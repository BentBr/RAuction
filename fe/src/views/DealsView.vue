<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { useDealDefaults, useRulesetDeals } from '@/api/hooks/rulesetDeals'
import { toDealQuery } from '@/api/dealQuery'
import { dealRejection } from '@/api/dealRejection'
import QueryState from '@/components/common/QueryState.vue'
import RulesetGate from '@/components/common/RulesetGate.vue'
import DealFilters from '@/components/deals/DealFilters.vue'
import DealsIntro from '@/components/deals/DealsIntro.vue'
import DealsTable from '@/components/deals/DealsTable.vue'
import { useDealFilters } from '@/composables/useDealFilters'
import { usePagination } from '@/composables/usePagination'
import { hasDealSettings, needsDealDefaults } from '@/utils/dealSettings'
import { useActiveRuleset } from '@/composables/useActiveRuleset'

const { t } = useI18n()
const activeRuleset = useActiveRuleset()
const { page, size } = usePagination()

// The introduction's close button goes away with it, so focus moves to the page heading instead of being lost.
const heading = ref<HTMLElement | null>(null)
async function focusHeading(): Promise<void> {
    await nextTick()
    heading.value?.focus()
}

// The defaults are loaded on their own, so they are known whatever the filtered request does.
const defaultsQuery = useDealDefaults(activeRuleset)
const defaults = computed(() => defaultsQuery.data.value ?? null)
const { faction, classId, subclassId, settings } = useDealFilters(defaults)

// A value judged against a server default (a lone days value, a maximum sold without a minimum): no request until the defaults are known.
const holding = computed(() => defaultsQuery.isPending.value && needsDealDefaults(settings.value))
const query = computed(() =>
    holding.value
        ? null
        : toDealQuery(
              { faction: faction.value, classId: classId.value, subclassId: subclassId.value },
              settings.value,
              page.value,
              size.value,
              defaults.value,
          ),
)
const deals = useRulesetDeals(activeRuleset, query)
const { data } = deals

// The server knows the limits of the settings; its complaint about one belongs to that setting.
const rejection = computed(() => dealRejection(deals.error.value))
// Any choice or setting narrows the list, so an empty one is not about missing history.
const filtered = computed(() => faction.value !== null || classId.value !== null || hasDealSettings(settings.value))
const invalidSettings = computed(() => query.value === null && !holding.value)
</script>

<template>
    <section>
        <h1 ref="heading" class="text-h6" tabindex="-1">{{ t('deals.title') }}</h1>
        <p class="text-body-2 text-medium-emphasis mb-3">{{ t('deals.intro') }}</p>
        <DealsIntro @dismissed="focusHeading" />
        <RulesetGate>
            <DealFilters :rejection="rejection" :defaults="defaults" />
            <v-progress-linear v-if="holding" class="deals-holding" indeterminate height="2" color="primary" />
            <v-alert v-else-if="invalidSettings" type="warning" density="compact" :text="t('deals.fixSettings')" />
            <QueryState
                v-else-if="rejection === null"
                :error="deals.error.value"
                :pending="deals.isPending.value && query !== null"
                :fetching="deals.isFetching.value"
                :has-data="data !== undefined"
                :empty="data !== undefined && data.items.length === 0 && data.meta.total === 0"
                :empty-text="filtered ? t('deals.emptyFiltered') : t('deals.empty')"
                @retry="deals.refetch()"
            >
                <DealsTable :deals="data?.items ?? []" :total="data?.meta.total ?? 0" />
            </QueryState>
        </RulesetGate>
    </section>
</template>
