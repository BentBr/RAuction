import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

import { useRulesetStore } from '@/stores/ruleset'

import { ruleset, rulesetMarket } from '../helpers/fixtures'

const empty = ruleset('empty', { markets: [rulesetMarket('alliance', { empty: true })] })

describe('ruleset store', () => {
    beforeEach(() => {
        setActivePinia(createPinia())
    })

    it('picks the first ruleset with listings when nothing is stored', () => {
        const store = useRulesetStore()
        store.reconcile([empty, ruleset('pvp'), ruleset('normal')])
        expect(store.rulesetKey).toBe('pvp')
        expect(localStorage.getItem('rauction.ruleset')).toBe('pvp')
    })

    it('keeps a stored key that is still listed', () => {
        localStorage.setItem('rauction.ruleset', 'normal')
        const store = useRulesetStore()
        store.reconcile([ruleset('pvp'), ruleset('normal')])
        expect(store.rulesetKey).toBe('normal')
    })

    it('replaces a stored key nobody lists', () => {
        localStorage.setItem('rauction.ruleset', 'gone')
        const store = useRulesetStore()
        store.reconcile([ruleset('pvp'), ruleset('normal')])
        expect(store.rulesetKey).toBe('pvp')
        expect(localStorage.getItem('rauction.ruleset')).toBe('pvp')
    })

    it('replaces a stored ruleset whose houses are all empty', () => {
        localStorage.setItem('rauction.ruleset', 'empty')
        const store = useRulesetStore()
        store.reconcile([empty, ruleset('pvp')])
        expect(store.rulesetKey).toBe('pvp')
    })

    it('has no selection when no ruleset has listings', () => {
        localStorage.setItem('rauction.ruleset', 'pvp')
        const store = useRulesetStore()
        store.reconcile([empty])
        expect(store.rulesetKey).toBeNull()
    })

    it('persists the selection', () => {
        const store = useRulesetStore()
        store.setRuleset('roleplay')
        expect(store.rulesetKey).toBe('roleplay')
        expect(localStorage.getItem('rauction.ruleset')).toBe('roleplay')
    })

    it('ignores an empty stored value', () => {
        localStorage.setItem('rauction.ruleset', '')
        expect(useRulesetStore().rulesetKey).toBeNull()
    })
})
