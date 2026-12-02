import { computed, type MaybeRefOrGetter, toValue } from 'vue'
import { useRoute } from 'vue-router'

import { useCategories } from '@/api/hooks/categories'
import type { Faction } from '@/api/types'
import {
    DEAL_QUERY_KEYS,
    type DealAmountField,
    type DealDefaults,
    type DealField,
    DEAL_FIELD_SPECS,
    MAX_FIELD_LENGTH,
    parseDealSettings,
    validateDealSettings,
} from '@/utils/dealSettings'
import { parseFaction } from '@/utils/faction'
import { parseOptionalInt } from '@/utils/query'

import { useQueryPatch } from './useQueryPatch'

/**
 * The suggested-buys filters, kept in the URL so a link reproduces the view: the faction
 * (`?faction=`, absent means all three houses), the item category (`?class=`, and `?subclass=`
 * only with a class) and the optional settings (absent means the server default, or no limit). Any
 * change starts again at the first page; choosing another class clears the subclass, and once the
 * classes are loaded a subclass the chosen class does not have is ignored. With the server
 * `defaults` (known once a response arrived) the days and sold fields are also checked against the
 * defaults they depend on.
 */
export function useDealFilters(defaults: MaybeRefOrGetter<DealDefaults | null> = null) {
    const route = useRoute()
    const { replaceQuery } = useQueryPatch()
    const categories = useCategories()

    const faction = computed<Faction | null>(() => parseFaction(route.query['faction']))
    const classId = computed(() => parseOptionalInt(route.query['class'], { min: 0 }))
    const subclassId = computed(() => {
        const parsed = classId.value === null ? null : parseOptionalInt(route.query['subclass'], { min: 0 })
        const selected = categories.data.value?.find(({ id }) => id === classId.value)
        const foreign = selected !== undefined && !selected.subclasses.some(({ id }) => id === parsed)
        return foreign ? null : parsed
    })
    const settings = computed(() => parseDealSettings(route.query))
    const errors = computed(() => validateDealSettings(settings.value, toValue(defaults)))

    function write(patch: Record<string, string | null>): Promise<void> {
        return replaceQuery((latest) => {
            const rest = Object.entries(latest).filter(([key]) => key !== 'page' && !(key in patch))
            const set = Object.entries(patch).filter((entry): entry is [string, string] => entry[1] !== null)
            return Object.fromEntries([...rest, ...set])
        })
    }

    function setFaction(next: Faction | null): Promise<void> {
        return write({ faction: next })
    }

    /** Choose the class (clearing the subclass) or the subclass of the chosen class; `null` clears. */
    function setCategory(change: { classId: number | null } | { subclassId: number | null }): Promise<void> {
        if ('classId' in change) {
            return write({ class: change.classId === null ? null : String(change.classId), subclass: null })
        }
        return write({ subclass: change.subclassId === null ? null : String(change.subclassId) })
    }

    /** Set a field to what the user typed (digits only); empty clears it. */
    function setField(field: DealField, raw: string | null): Promise<void> {
        const text = (raw ?? '').replace(/\D/g, '').slice(0, MAX_FIELD_LENGTH)
        return write({ [DEAL_FIELD_SPECS[field].key]: text === '' ? null : text })
    }

    /** Set an amount field to copper, or clear it. */
    function setAmount(field: DealAmountField, copper: number | null): Promise<void> {
        return write({ [DEAL_FIELD_SPECS[field].key]: copper === null ? null : String(copper) })
    }

    /** Back to the server defaults and no limits; the faction and the category stay, they are no settings. */
    function resetSettings(): Promise<void> {
        const cleared = Object.fromEntries(DEAL_QUERY_KEYS.map((key) => [key, null]))
        return write(cleared)
    }

    return {
        faction,
        classId,
        subclassId,
        settings,
        errors,
        categories,
        setFaction,
        setCategory,
        setField,
        setAmount,
        resetSettings,
    }
}
