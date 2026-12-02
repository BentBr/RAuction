<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useScans } from '@/api/hooks/scans'
import type { ScanStatus } from '@/api/types'
import FactionToggle from '@/components/common/FactionToggle.vue'
import QueryState from '@/components/common/QueryState.vue'
import RulesetGate from '@/components/common/RulesetGate.vue'
import TimeText from '@/components/common/TimeText.vue'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { useEnumLabel } from '@/composables/useEnumLabel'
import { useFactionFilter } from '@/composables/useFactionFilter'
import { useSelectedRuleset } from '@/composables/useSelectedRuleset'
import { formatCount } from '@/utils/number'

const { t } = useI18n()
const label = useEnumLabel()
const selected = useSelectedRuleset()
const { faction, market, available, setFaction } = useFactionFilter(() => selected.ruleset.value?.markets ?? [])
const { page, size, setPage, setSize } = usePagination()
const scans = useScans(() => market.value?.house_id ?? null, page, size)
const { data } = scans

// A stored key the loaded list no longer has: the user has to pick again.
const unlistedRuleset = computed(
    () => !selected.isPending.value && !selected.error.value && selected.ruleset.value === undefined,
)
const error = computed(() => (selected.ruleset.value === undefined ? selected.error.value : scans.error.value))
const pending = computed(() => selected.isPending.value || scans.isPending.value)
const retry = (): unknown => (selected.ruleset.value === undefined ? selected.refetch() : scans.refetch())

// Every status of the contract has a colour. The lookup stays open to other text: a page loaded before
// an API upgrade can meet a status added since, which gets the neutral colour.
const STATUS_COLOR: Partial<Record<string, string>> = {
    ok: 'success',
    failed: 'error',
    rejected: 'warning',
} satisfies Record<ScanStatus, string>

const headers = computed(() => [
    { key: 'started_at', title: t('scans.started'), sortable: false },
    { key: 'kind', title: t('scans.kind'), sortable: false },
    { key: 'status', title: t('scans.status'), sortable: false },
    { key: 'listing_count', title: t('scans.listings'), sortable: false, align: 'end' as const },
    { key: 'skipped_count', title: t('scans.skipped'), sortable: false, align: 'end' as const },
    { key: 'source_modified_at', title: t('scans.published'), sortable: false },
    { key: 'error', title: t('scans.error'), sortable: false },
])
</script>

<template>
    <section>
        <h1 class="text-h6">{{ t('scans.title') }}</h1>
        <p class="text-body-2 text-medium-emphasis mb-3">{{ t('scans.subtitle') }}</p>
        <RulesetGate>
            <v-alert v-if="unlistedRuleset" type="info" :text="t('ruleset.select')" />
            <template v-else>
                <FactionToggle
                    :faction="faction"
                    :available="available"
                    :label="t('scans.faction')"
                    class="mb-3"
                    @choose="setFaction"
                />
                <QueryState
                    :error="error"
                    :pending="pending"
                    :fetching="scans.isFetching.value"
                    :has-data="data !== undefined"
                    :empty="data?.items.length === 0 && data.meta.total === 0"
                    :empty-text="t('scans.empty')"
                    @retry="retry()"
                >
                    <v-data-table-server
                        class="card-table"
                        mobile-breakpoint="md"
                        :headers="headers"
                        :items="data?.items ?? []"
                        :items-length="data?.meta.total ?? 0"
                        :page="page"
                        :items-per-page="size"
                        :items-per-page-options="[...PAGE_SIZES]"
                        :no-data-text="t('common.noRowsOnPage')"
                        item-value="id"
                        @update:page="setPage"
                        @update:items-per-page="setSize"
                    >
                        <template #item.started_at="{ item }"><TimeText :iso="item.started_at" /></template>
                        <template #item.kind="{ item }">{{ label('scans.kinds', item.kind) }}</template>
                        <template #item.status="{ item }">
                            <v-chip :color="STATUS_COLOR[item.status] ?? 'secondary'">
                                {{ label('scans.statuses', item.status) }}
                            </v-chip>
                            <span class="visually-hidden">{{ label('scans.statusHint', item.status) }}</span>
                        </template>
                        <template #item.listing_count="{ item }">
                            <span class="tabular">{{ formatCount(item.listing_count) }}</span>
                        </template>
                        <template #item.skipped_count="{ item }">
                            <span class="tabular">{{ formatCount(item.skipped_count) }}</span>
                        </template>
                        <template #item.source_modified_at="{ item }"
                            ><TimeText :iso="item.source_modified_at"
                        /></template>
                        <template #item.error="{ item }">
                            <span v-if="item.error" class="text-error">{{
                                label('scans.errorKinds', item.error)
                            }}</span>
                        </template>
                    </v-data-table-server>
                </QueryState>
            </template>
        </RulesetGate>
    </section>
</template>
