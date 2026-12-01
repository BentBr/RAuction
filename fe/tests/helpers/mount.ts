import { VueQueryPlugin } from '@tanstack/vue-query'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import { createVuetify } from 'vuetify'
import type { Component } from 'vue'

import { createQueryClient } from '@/api/queryClient'
import { vuetifyOptions } from '@/design-system'
import { createAppI18n } from '@/i18n'
import { routes } from '@/router'

interface MountOptions {
    /** Initial route, e.g. `/scans?page=2`. */
    route?: string
    props?: Record<string, unknown>
    slots?: Record<string, string>
}

/** Mount `component` with every plugin the app installs, against a memory router. */
export async function mountApp(component: Component, options: MountOptions = {}) {
    const router: Router = createRouter({ history: createMemoryHistory(), routes })
    await router.push(options.route ?? '/')
    await router.isReady()
    const pinia = createPinia()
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
