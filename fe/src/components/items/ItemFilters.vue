<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useCategories } from '@/api/hooks/categories'
import ApiErrorAlert from '@/components/common/ApiErrorAlert.vue'
import CopperInput from '@/components/common/CopperInput.vue'
import DigitsField from '@/components/common/DigitsField.vue'
import FactionMultiToggle from '@/components/common/FactionMultiToggle.vue'
import FilterGroup from '@/components/common/FilterGroup.vue'
import { useRouteKey } from '@/composables/useRouteKey'
import { useDebouncedText } from '@/composables/useDebouncedText'
import { useItemFilters } from '@/composables/useItemFilters'
import {
    hasActiveFilters,
    levelRangeInvalid,
    priceRangeInvalid,
    MAX_LEVEL,
    MAX_SEARCH_LENGTH,
    normalizeSearch,
    QUALITIES,
} from '@/utils/itemFilters'
import { qualityVar } from '@/utils/quality'

const { t } = useI18n()
const { filters, update, reset } = useItemFilters()
const categories = useCategories()

const { text: search, flush: flushSearch } = useDebouncedText(
    () => filters.value.search,
    (value) => void update({ search: value }),
    normalizeSearch,
    300,
    useRouteKey(),
)

const classItems = computed(() => (categories.data.value ?? []).map(({ id, name }) => ({ title: name, value: id })))
const subclassItems = computed(() => {
    const selected = categories.data.value?.find(({ id }) => id === filters.value.classId)
    return (selected?.subclasses ?? []).map(({ id, name }) => ({ title: name, value: id }))
})
const qualityItems = computed(() =>
    QUALITIES.map((quality) => ({ title: t(`items.quality.${quality}`), value: quality })),
)
const levelError = computed(() => (levelRangeInvalid(filters.value) ? [t('items.levelRangeError')] : []))
const priceError = computed(() => (priceRangeInvalid(filters.value) ? [t('items.priceRangeError')] : []))

const levelFields = [
    { key: 'levelMin', label: 'items.from', name: 'items.levelMin' },
    { key: 'levelMax', label: 'items.to', name: 'items.levelMax' },
] as const

/** A typed level as a number (the field holds it to the levels that exist); empty is no limit. */
function setLevel(key: (typeof levelFields)[number]['key'], typed: string): void {
    const level = typed === '' ? null : Number(typed)
    void update(key === 'levelMin' ? { levelMin: level } : { levelMax: level })
}
</script>

<template>
    <form class="item-filters mb-3" role="search" @submit.prevent>
        <ApiErrorAlert v-if="categories.error.value" :error="categories.error.value" @retry="categories.refetch()" />
        <div class="item-filters__row item-filters__row--top">
            <v-text-field
                v-model="search"
                :label="t('items.search')"
                :maxlength="MAX_SEARCH_LENGTH"
                type="search"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @blur="flushSearch"
                @keydown.enter="flushSearch"
            />
            <v-select
                :model-value="filters.classId"
                :items="classItems"
                :label="t('items.class')"
                :loading="categories.isPending.value"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @update:model-value="update({ classId: $event })"
            />
            <v-select
                :model-value="filters.subclassId"
                :items="subclassItems"
                :label="t('items.subclass')"
                :disabled="filters.classId === null"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @update:model-value="update({ subclassId: $event })"
            />
            <v-select
                :model-value="filters.quality"
                :items="qualityItems"
                :label="t('items.qualityLabel')"
                density="compact"
                variant="outlined"
                clearable
                hide-details
                @update:model-value="update({ quality: $event })"
            >
                <template #item="{ props: itemProps, item }">
                    <v-list-item
                        v-bind="itemProps"
                        :style="{ '--quality': qualityVar(item.value) }"
                        class="quality-text"
                    />
                </template>
                <template #selection="{ item }">
                    <span :style="{ '--quality': qualityVar(item.value) }" class="quality-text">{{ item.title }}</span>
                </template>
            </v-select>
        </div>
        <div class="item-filters__row item-filters__row--factions">
            <span class="text-caption text-medium-emphasis">{{ t('items.factionsGroup') }}</span>
            <FactionMultiToggle
                :model-value="filters.factions"
                :label="t('items.factionsGroup')"
                @update:model-value="update({ factions: $event })"
            />
        </div>
        <div class="item-filters__row item-filters__row--bottom">
            <FilterGroup :label="t('items.levelGroup')">
                <DigitsField
                    v-for="field in levelFields"
                    :key="field.key"
                    :model-value="String(filters[field.key] ?? '')"
                    :max-length="String(MAX_LEVEL).length"
                    :max="MAX_LEVEL"
                    :label="t(field.label)"
                    :aria-label="t(field.name)"
                    :error-messages="field.key === 'levelMin' ? levelError : []"
                    density="compact"
                    variant="outlined"
                    hide-details="auto"
                    @update:model-value="setLevel(field.key, $event)"
                />
            </FilterGroup>
            <FilterGroup :label="t('items.priceGroup')">
                <CopperInput
                    :model-value="filters.priceMin"
                    :label="t('items.from')"
                    :aria-label="t('items.priceMin')"
                    :error-messages="priceError"
                    @update:model-value="update({ priceMin: $event })"
                />
                <CopperInput
                    :model-value="filters.priceMax"
                    :label="t('items.to')"
                    :aria-label="t('items.priceMax')"
                    @update:model-value="update({ priceMax: $event })"
                />
            </FilterGroup>
            <div class="item-filters__actions">
                <v-switch
                    :model-value="filters.listedOnly"
                    :label="t('items.listedOnly')"
                    color="primary"
                    density="compact"
                    hide-details
                    @update:model-value="update({ listedOnly: $event === true })"
                />
                <v-btn v-if="hasActiveFilters(filters)" variant="text" @click="reset()">{{ t('items.reset') }}</v-btn>
            </div>
        </div>
    </form>
</template>

<style scoped>
.quality-text {
    color: rgb(var(--quality));
}
.item-filters__row {
    display: grid;
    gap: 12px 16px;
    align-items: start;
}
.item-filters__row + .item-filters__row {
    margin-top: 12px;
}
.item-filters__row--top {
    grid-template-columns: 2fr repeat(3, minmax(0, 1fr));
}
.item-filters__row--factions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
}
.item-filters__row--bottom {
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) 20rem;
    /* The group label sits above its fields, so the switch lines up with the fields' row. */
    align-items: end;
}
.item-filters__actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
}
/* Tablet: two columns. */
@media (max-width: 1099px) {
    .item-filters__row--top,
    .item-filters__row--bottom {
        grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .item-filters__actions {
        grid-column: 1 / -1;
    }
}
/* Phone: one column. */
@media (max-width: 599px) {
    .item-filters__row--top,
    .item-filters__row--bottom {
        grid-template-columns: minmax(0, 1fr);
    }
}
</style>
