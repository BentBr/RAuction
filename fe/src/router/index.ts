import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'

export const routes: RouteRecordRaw[] = [
    { path: '/', redirect: '/deals' },
    { path: '/deals', name: 'deals', component: () => import('@/views/PendingView.vue') },
    { path: '/items', name: 'items', component: () => import('@/views/PendingView.vue') },
    { path: '/items/:itemId(\\d+)', name: 'item', component: () => import('@/views/PendingView.vue') },
    { path: '/scans', name: 'scans', component: () => import('@/views/ScansView.vue') },
    { path: '/:pathMatch(.*)*', redirect: '/deals' },
]

export const router = createRouter({ history: createWebHistory(), routes })
