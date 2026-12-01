import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'

declare module 'vue-router' {
    interface RouteMeta {
        /** i18n key of the page name: the document title and the navigation label. */
        titleKey?: string
    }
}

export const routes: RouteRecordRaw[] = [
    { path: '/', redirect: '/deals' },
    {
        path: '/deals',
        name: 'deals',
        meta: { titleKey: 'nav.deals' },
        component: () => import('@/views/PendingView.vue'),
    },
    {
        path: '/items',
        name: 'items',
        meta: { titleKey: 'nav.items' },
        component: () => import('@/views/PendingView.vue'),
    },
    {
        path: '/items/:itemId(\\d+)',
        name: 'item',
        meta: { titleKey: 'nav.item' },
        component: () => import('@/views/PendingView.vue'),
    },
    {
        path: '/scans',
        name: 'scans',
        meta: { titleKey: 'nav.scans' },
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
