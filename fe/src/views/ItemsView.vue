<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useRulesetItems } from '@/api/hooks/rulesetItems'
import { toApiQuery } from '@/api/rulesetItemQuery'
import QueryState from '@/components/common/QueryState.vue'
import ItemFilters from '@/components/items/ItemFilters.vue'
import ItemsTable from '@/components/items/ItemsTable.vue'
import { useItemFilters } from '@/composables/useItemFilters'
import { usePagination } from '@/composables/usePagination'
import { useRulesetStore } from '@/stores/ruleset'

const { t } = useI18n()
const store = useRulesetStore()
const { filters } = useItemFilters()
const { page, size } = usePagination()

const query = computed(() => toApiQuery(filters.value, page.value, size.value))
const items = useRulesetItems(() => store.rulesetKey, query)
const { data } = items
</script>

<template>
    <section>
        <h1 class="text-h6">{{ t('items.title') }}</h1>
        <p class="text-body-2 text-medium-emphasis mb-3">{{ t('items.subtitle') }}</p>
        <v-alert v-if="store.rulesetKey === null" type="info" :text="t('ruleset.select')" />
        <template v-else>
            <ItemFilters />
            <QueryState
                :error="items.error.value"
                :pending="items.isPending.value && query !== null"
                :fetching="items.isFetching.value"
                :has-data="data !== undefined"
                :empty="data !== undefined && data.items.length === 0 && data.meta.total === 0"
                :empty-text="t('items.empty')"
                @retry="items.refetch()"
            >
                <ItemsTable v-if="query !== null" :items="data?.items ?? []" :total="data?.meta.total ?? 0" />
            </QueryState>
        </template>
    </section>
</template>
