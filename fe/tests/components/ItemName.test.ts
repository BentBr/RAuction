import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import ItemName from '@/components/items/ItemName.vue'
import source from '@/components/items/ItemName.vue?raw'

import { itemTooltip, tooltipParts } from '../helpers/fixtures'
import { stubHover } from '../helpers/hover'
import { mountApp } from '../helpers/mount'

const get = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ client: { GET: get } }))

const BASE = { itemId: 7, name: 'Thunderfury', quality: 'LEGENDARY', iconUrl: null }

describe('ItemName', () => {
    it('links to the item page and shows no variant caption for the plain item', async () => {
        const { wrapper } = await mountApp(ItemName, { props: BASE })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7')
        expect(wrapper.text()).toBe('Thunderfury')
        expect(wrapper.find('.item-name__variant').exists()).toBe(false)
    })

    it('opens the variant and shows it as a caption', async () => {
        const { wrapper } = await mountApp(ItemName, { props: { ...BASE, variant: 'b:5,12742' } })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7?variant=b:5,12742')
        expect(wrapper.get('.item-name__variant').text()).toBe('b:5,12742')
    })

    it('reads the caption from the variant label and keeps the raw key in the link', async () => {
        const variantLabel = { name: 'of the Monkey', stats: ['agility', 'stamina'], level: 16 }
        const { wrapper } = await mountApp(ItemName, { props: { ...BASE, variant: 'b:5,12742', variantLabel } })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7?variant=b:5,12742')
        expect(wrapper.get('.item-name__variant').text()).toBe('of the Monkey (Agility, Stamina) · level 16')
    })

    it('opens the item on the given house, after the variant', async () => {
        const { wrapper } = await mountApp(ItemName, { props: { ...BASE, faction: 'horde' } })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7?faction=horde')
        const both = await mountApp(ItemName, { props: { ...BASE, variant: 'b:5', faction: 'neutral' } })
        expect(both.wrapper.get('a').attributes('href')).toBe('/items/7?variant=b:5&faction=neutral')
    })

    it('treats an empty variant as the plain item', async () => {
        const { wrapper } = await mountApp(ItemName, { props: { ...BASE, variant: '' } })
        expect(wrapper.get('a').attributes('href')).toBe('/items/7')
        expect(wrapper.find('.item-name__variant').exists()).toBe(false)
    })

    it('underlines the name only on hover and keyboard focus', () => {
        const rules = [...source.matchAll(/([^{}]+)\{([^}]*)\}/g)].map(([, selector, body]) => [selector?.trim(), body])
        const underlined = rules.filter(([, body]) => body?.includes('underline')).map(([selector]) => selector)
        expect(underlined).toEqual(['.item-name:hover .item-name__text,\n.item-name:focus-visible .item-name__text'])
        expect(source.match(/\.item-name__variant \{/g)).toHaveLength(1)
    })

    describe('tooltip', () => {
        beforeEach(() => {
            stubHover(true)
            get.mockReset()
            get.mockResolvedValue({
                data: { data: itemTooltip(7, { name: 'Thunderfury', tooltip: tooltipParts({ slot: 'One-Hand' }) }) },
            })
        })

        it('asks for nothing until the link is focused, then shows the card for the link', async () => {
            const { wrapper } = await mountApp(ItemName, { props: BASE })
            await flushPromises()
            expect(get).not.toHaveBeenCalled()
            const link = wrapper.get('a')
            link.element.focus()
            await flushPromises()
            const card = document.body.querySelector('[role="tooltip"]')
            expect(card?.textContent).toContain('One-Hand')
            expect(link.attributes('aria-describedby')).toBe(card?.id)
            expect(get).toHaveBeenCalledTimes(1)
        })

        it('names the variant in the card', async () => {
            const variantLabel = { name: 'of the Monkey', stats: ['agility'], level: 16 }
            const { wrapper } = await mountApp(ItemName, { props: { ...BASE, variant: 'b:5', variantLabel } })
            wrapper.get('a').element.focus()
            await flushPromises()
            const card = document.body.querySelector('[role="tooltip"]')
            expect(card?.textContent).toContain('Thunderfury of the Monkey')
            expect(card?.textContent).toContain('Random enchantment: Agility')
        })
    })
})
