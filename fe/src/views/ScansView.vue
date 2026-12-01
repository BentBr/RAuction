<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useScans } from '@/api/hooks/scans'
import QueryState from '@/components/common/QueryState.vue'
import TimeText from '@/components/common/TimeText.vue'
import { PAGE_SIZES, usePagination } from '@/composables/usePagination'
import { useEnumLabel } from '@/composables/useEnumLabel'
import { useMarketStore } from '@/stores/market'
import { formatCount } from '@/utils/number'

const { t } = useI18n()
const label = useEnumLabel()
const store = useMarketStore()
const { page, size, setPage, setSize } = usePagination()
const { data, error, isPending, isFetching, refetch } = useScans(() => store.houseId, page, size)

const STATUS_COLOR: Record<string, string> = { ok: 'success', failed: 'error', rejected: 'warning' }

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
        <v-alert v-if="store.houseId === null" type="info" :text="t('market.select')" />
        <QueryState
            v-else
            :error="error"
            :pending="isPending"
            :fetching="isFetching"
            :empty="data?.items.length === 0 && data.meta.total === 0"
            :empty-text="t('scans.empty')"
            @retry="refetch()"
        >
            <v-data-table-server
                :headers="headers"
                :items="data?.items ?? []"
                :items-length="data?.meta.total ?? 0"
                :page="page"
                :items-per-page="size"
                :items-per-page-options="[...PAGE_SIZES]"
                :no-data-text="t('scans.empty')"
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
                <template #item.source_modified_at="{ item }"><TimeText :iso="item.source_modified_at" /></template>
                <template #item.error="{ item }">
                    <span v-if="item.error" class="text-error">{{ label('scans.errorKinds', item.error) }}</span>
                </template>
            </v-data-table-server>
        </QueryState>
    </section>
</template>
