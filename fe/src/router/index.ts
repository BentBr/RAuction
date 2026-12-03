import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'

import { rememberListSearch } from './listSearch'
import { addRulesetGuard } from './rulesetGuard'

declare module 'vue-router' {
    interface RouteMeta {
        /** i18n key of the page name: the document title and the navigation label. */
        titleKey?: string
        /** The page shows one game ruleset's data, so its address carries `?ruleset=`. */
        rulesetScoped?: boolean
    }
}

export const routes: RouteRecordRaw[] = [
    { path: '/', redirect: '/deals' },
    {
        path: '/deals',
        name: 'deals',
        meta: { titleKey: 'nav.deals', rulesetScoped: true },
        component: () => import('@/views/DealsView.vue'),
    },
    {
        path: '/items',
        name: 'items',
        meta: { titleKey: 'nav.items', rulesetScoped: true },
        component: () => import('@/views/ItemsView.vue'),
    },
    {
        path: '/items/:itemId(\\d+)',
        name: 'item',
        meta: { titleKey: 'nav.item', rulesetScoped: true },
        component: () => import('@/views/ItemView.vue'),
    },
    {
        path: '/scans',
        name: 'scans',
        meta: { titleKey: 'nav.scans', rulesetScoped: true },
        component: () => import('@/views/ScansView.vue'),
    },
    {
        path: '/health',
        name: 'health',
        meta: { titleKey: 'nav.health' },
        component: () => import('@/views/HealthView.vue'),
    },
    { path: '/:pathMatch(.*)*', redirect: '/deals' },
]

export const router = createRouter({ history: createWebHistory(), routes })
addRulesetGuard(router)
rememberListSearch(router)
