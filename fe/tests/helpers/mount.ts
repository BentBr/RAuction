import { VueQueryPlugin } from '@tanstack/vue-query'
import { mount } from '@vue/test-utils'
import { createPinia, type Pinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import { createVuetify } from 'vuetify'
import type { Component } from 'vue'

import { createQueryClient } from '@/api/queryClient'
import { vuetifyOptions } from '@/design-system'
import { createAppI18n } from '@/i18n'
import { routes } from '@/router'
import { useRulesetStore } from '@/stores/ruleset'
import { rememberListSearch } from '@/router/listSearch'
import { addRulesetGuard } from '@/router/rulesetGuard'

interface MountOptions {
    /** Initial route, e.g. `/scans?page=2`. */
    route?: string
    props?: Record<string, unknown>
    slots?: Record<string, string>
}

/** Mount `component` with every plugin the app installs, against a memory router. */
export async function mountApp(component: Component, options: MountOptions = {}) {
    const pinia = createPinia()
    setActivePinia(pinia)
    const router: Router = createRouter({ history: createMemoryHistory(), routes })
    addRulesetGuard(router)
    rememberListSearch(router)
    await router.push(options.route ?? '/')
    await router.isReady()
    const queryClient = createQueryClient({ retry: false })
    const wrapper = mount(component, {
        props: options.props ?? {},
        slots: options.slots ?? {},
        attachTo: document.body,
        global: {
            plugins: [pinia, router, createAppI18n(), createVuetify(vuetifyOptions), [VueQueryPlugin, { queryClient }]],
        },
    })
    return { wrapper, router, pinia, queryClient }
}

/** A route with the `ruleset` query a ruleset page carries, keeping its other query keys. */
export function withRuleset(route: string, key: string): string {
    return `${route}${route.includes('?') ? '&' : '?'}ruleset=${key}`
}

/** The query of the current route without the `ruleset` key, for asserting what a page's own controls wrote. */
export function pageQuery(router: Router): Record<string, unknown> {
    return Object.fromEntries(Object.entries(router.currentRoute.value.query).filter(([key]) => key !== 'ruleset'))
}

/** Change the ruleset the way the picker does on a ruleset page: the address first, then the store. */
export async function switchRuleset(result: { router: Router; pinia: Pinia }, key: string): Promise<void> {
    await result.router.replace({ query: { ...result.router.currentRoute.value.query, ruleset: key } })
    useRulesetStore(result.pinia).setRuleset(key)
}
