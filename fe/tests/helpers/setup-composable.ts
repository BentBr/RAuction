import { defineComponent } from 'vue'

import { mountApp } from './mount'

/** Run a composable inside a component of the full app and return what it returns. */
export async function useComposable<T>(composable: () => T, route = '/') {
    let result: T | undefined
    const component = defineComponent({
        setup() {
            result = composable()
            return () => null
        },
    })
    const app = await mountApp(component, { route })
    if (result === undefined) throw new Error('composable did not run')
    return { ...app, result }
}
