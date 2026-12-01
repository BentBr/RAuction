import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'

import { useDocumentTitle } from '@/composables/useDocumentTitle'
import { usePageTitle } from '@/composables/usePageTitle'

import { mountApp } from '../helpers/mount'

const name = ref<string | null>('Thunderfury')

const Page = defineComponent({
    setup() {
        usePageTitle(() => name.value)
        return () => h('div')
    },
})

const Shell = defineComponent({
    props: { showPage: { type: Boolean, default: true } },
    setup(props) {
        useDocumentTitle()
        return () => (props.showPage ? h(Page) : h('div'))
    },
})

describe('page title', () => {
    it('titles the document after the page while it is shown, then after the route again', async () => {
        name.value = 'Thunderfury'
        const { wrapper } = await mountApp(Shell, { route: '/scans' })
        expect(document.title).toBe('Thunderfury · rauction')
        name.value = 'Linen Cloth'
        await flushPromises()
        expect(document.title).toBe('Linen Cloth · rauction')
        await wrapper.setProps({ showPage: false })
        await flushPromises()
        expect(document.title).toBe('Scans · rauction')
    })

    it('keeps the route name while the page has no title yet', async () => {
        name.value = null
        await mountApp(Shell, { route: '/items/42' })
        expect(document.title).toBe('Item · rauction')
    })
})
