import { describe, expect, it } from 'vitest'

import ItemTooltip from '@/components/common/ItemTooltip.vue'
import source from '@/components/common/ItemTooltip.vue?raw'

import { itemTooltip, tooltipParts } from '../helpers/fixtures'
import { mountApp } from '../helpers/mount'

async function card(
    item: ReturnType<typeof itemTooltip>,
    variantLabel?: { name: string | null; stats: string[]; level: number | null },
) {
    const { wrapper } = await mountApp(ItemTooltip, { props: { item, variantLabel } })
    const lines = wrapper.findAll('.tooltip__line').map((line) => line.text())
    return { wrapper, lines }
}

const SHIELD = itemTooltip(2362, {
    name: 'Worn Wooden Shield',
    quality: 'COMMON',
    level: 1,
    tooltip: tooltipParts({
        slot: 'Off Hand',
        item_type: 'Shield',
        armor: '10 Armor',
        block: '25 Block',
        durability: 'Durability 20 / 20',
        sell_price: 1,
    }),
})

describe('ItemTooltip', () => {
    it('shows the name in its quality colour, the item level and the slot beside the type', async () => {
        const { wrapper, lines } = await card(SHIELD)
        const name = wrapper.get('.tooltip__name')
        expect(name.text()).toBe('Worn Wooden Shield')
        expect(wrapper.get('.tooltip').attributes('style')).toContain('--v-theme-tooltip-quality-common')
        expect(wrapper.get('.tooltip__level').text()).toBe('Item Level 1')
        expect(wrapper.get('.tooltip__pair').text()).toBe('Off HandShield')
        expect(lines).toEqual(['10 Armor', '25 Block', 'Durability 20 / 20'])
    })

    it('keeps the lines in the order of the game tooltip', async () => {
        const item = itemTooltip(1, {
            name: 'Thing',
            level: 20,
            tooltip: tooltipParts({
                binding: 'Binds when equipped',
                unique: 'Unique-Equipped',
                slot: 'Two-Hand',
                item_type: 'Sword',
                damage: '52 - 79 Damage',
                speed: 'Speed 3.20',
                dps: '(20.5 damage per second)',
                armor: '10 Armor',
                block: '3 Block',
                stats: [{ text: '+8 Strength', equip_bonus: false }],
                effects: ['Equip: Does a thing.'],
                set: { name: 'Set', title: 'The Set (0/2)', items: ['Thing'], effects: ['(2) Set: +5 Armor.'] },
                container: '6 Slot Bag',
                reagents: ['Linen Cloth'],
                crafting_reagent: 'Crafting Reagent',
                starts_quest: 'This Item Begins a Quest',
                durability: 'Durability 85 / 85',
                requirements: ['Requires Level 25', 'Requires Warrior'],
                description: 'It is old.',
                sell_price: 5709,
                name_note: 'Artisan',
            }),
        })
        const { wrapper } = await card(item)
        const text = wrapper.get('.tooltip').text()
        const order = [
            'Thing',
            'Artisan',
            'Item Level 20',
            'Binds when equipped',
            'Unique-Equipped',
            'Two-HandSword',
            '52 - 79 DamageSpeed 3.20',
            '(20.5 damage per second)',
            '10 Armor',
            '3 Block',
            '+8 Strength',
            'Equip: Does a thing.',
            'The Set (0/2)',
            '(2) Set: +5 Armor.',
            '6 Slot Bag',
            'Reagents:',
            'Linen Cloth',
            'Crafting Reagent',
            'This Item Begins a Quest',
            'Durability 85 / 85',
            'Requires Level 25',
            'Requires Warrior',
            '“It is old.”',
            'Sell Price:',
        ]
        const positions = order.map((part) => text.indexOf(part))
        expect(positions.every((position) => position >= 0)).toBe(true)
        expect([...positions].sort((a, b) => a - b)).toEqual(positions)
        expect(wrapper.get('.tooltip__note').text()).toBe('Artisan')
    })

    it('marks an equip bonus stat in green with a hidden marker and leaves plain ones white', async () => {
        const item = itemTooltip(2, {
            tooltip: tooltipParts({
                stats: [
                    { text: '+7 Stamina', equip_bonus: false },
                    { text: 'Equip: +14 Spell Power', equip_bonus: true },
                ],
            }),
        })
        const { wrapper } = await card(item)
        const [plain, bonus] = wrapper.findAll('.tooltip__stat')
        expect(plain?.classes()).not.toContain('tooltip__stat--bonus')
        expect(plain?.text()).toBe('+7 Stamina')
        expect(bonus?.classes()).toContain('tooltip__stat--bonus')
        expect(bonus?.get('.visually-hidden').text()).toBe('bonus')
        expect(plain?.find('.visually-hidden').exists()).toBe(false)
    })

    it('shows a set piece with its title, muted item names and effects', async () => {
        const item = itemTooltip(16697, {
            name: 'Devout Bracers',
            tooltip: tooltipParts({
                set: {
                    name: 'Vestments of the Devout',
                    title: 'Vestments of the Devout (0/8)',
                    items: ['Devout Belt', 'Devout Bracers'],
                    effects: ['(2) Set: +200 Armor.'],
                },
            }),
        })
        const { wrapper } = await card(item)
        expect(wrapper.get('.tooltip__set-title').text()).toBe('Vestments of the Devout (0/8)')
        expect(wrapper.findAll('.tooltip__set-item').map((line) => line.text())).toEqual([
            'Devout Belt',
            'Devout Bracers',
        ])
        expect(wrapper.get('.tooltip__set-effect').text()).toBe('(2) Set: +200 Armor.')
    })

    it('falls back to the set name when it has no title', async () => {
        const item = itemTooltip(3, {
            tooltip: tooltipParts({ set: { name: 'Plain Set', title: null, items: [], effects: [] } }),
        })
        const { wrapper } = await card(item)
        expect(wrapper.get('.tooltip__set-title').text()).toBe('Plain Set')
    })

    it('lists the reagents of a recipe under a heading and quotes the description', async () => {
        const item = itemTooltip(728, {
            name: 'Recipe: Westfall Stew',
            tooltip: tooltipParts({
                slot: 'Non-equippable',
                item_type: 'Cooking',
                requirements: ['Requires Cooking (75)'],
                description: 'Teaches you how to cook Westfall Stew.',
                reagents: ['Stringy Vulture Meat', 'Murloc Eye'],
                sell_price: 50,
            }),
        })
        const { wrapper } = await card(item)
        expect(wrapper.get('.tooltip__reagents-title').text()).toBe('Reagents:')
        expect(wrapper.findAll('.tooltip__reagent').map((line) => line.text())).toEqual([
            'Stringy Vulture Meat',
            'Murloc Eye',
        ])
        expect(wrapper.get('.tooltip__description').text()).toBe('“Teaches you how to cook Westfall Stew.”')
        expect(wrapper.get('.tooltip__sell').text()).toContain('Sell Price:')
        expect(wrapper.get('.tooltip__sell .visually-hidden').text()).toBe('50 copper')
    })

    it('shows a bag with its slot count', async () => {
        const item = itemTooltip(14155, {
            name: 'Mooncloth Bag',
            quality: 'UNCOMMON',
            tooltip: tooltipParts({
                slot: 'Bag',
                item_type: 'Bag',
                container: '18 Slot Bag',
                sell_price: 20000,
            }),
        })
        const { wrapper, lines } = await card(item)
        expect(lines).toContain('18 Slot Bag')
        expect(wrapper.get('.tooltip__sell .visually-hidden').text()).toBe('2 gold')
    })

    it('shows no sell price when there is none or it is zero', async () => {
        const none = await card(itemTooltip(4, { tooltip: tooltipParts({ sell_price: null }) }))
        expect(none.wrapper.find('.tooltip__sell').exists()).toBe(false)
        const zero = await card(itemTooltip(5, { tooltip: tooltipParts({ sell_price: 0 }) }))
        expect(zero.wrapper.find('.tooltip__sell').exists()).toBe(false)
    })

    it('shows only the catalogue header and a note for an item without details', async () => {
        const item = itemTooltip(19019, {
            name: 'Thunderfury',
            quality: 'LEGENDARY',
            level: 80,
            required_level: 60,
            tooltip: null,
            fetched_at: null,
        })
        const { wrapper } = await card(item)
        expect(wrapper.get('.tooltip__name').text()).toBe('Thunderfury')
        expect(wrapper.get('.tooltip__level').text()).toBe('Item Level 80')
        expect(wrapper.get('.tooltip__required').text()).toBe('Requires Level 60')
        expect(wrapper.get('.tooltip__empty').text()).toBe('Details are not available for this item yet.')
        expect(wrapper.find('.tooltip__footer').exists()).toBe(false)
    })

    it('says that no details exist for an item that was looked up and has none', async () => {
        const looked = await card(itemTooltip(14, { tooltip: null, fetched_at: '2026-12-01T10:00:00Z' }))
        expect(looked.wrapper.get('.tooltip__empty').text()).toBe('No details exist for this item.')
        const never = await card(itemTooltip(15, { tooltip: null, fetched_at: null }))
        expect(never.wrapper.get('.tooltip__empty').text()).toBe('Details are not available for this item yet.')
    })

    it('keeps the line breaks of a multi-line description', async () => {
        const item = itemTooltip(16, { tooltip: tooltipParts({ description: 'First line.\nSecond line.' }) })
        const { wrapper } = await card(item)
        expect(wrapper.get('.tooltip__description').text()).toContain('First line.\nSecond line.')
        expect(source).toMatch(/\.tooltip__description \{[^}]*white-space: pre-line/)
    })

    it('omits the levels the catalogue does not know', async () => {
        const { wrapper } = await card(itemTooltip(6, { level: 0, required_level: 0, tooltip: null }))
        expect(wrapper.find('.tooltip__level').exists()).toBe(false)
        expect(wrapper.find('.tooltip__required').exists()).toBe(false)
    })

    it('says that Classic data may differ, and says nothing for the live game', async () => {
        const classic = await card(itemTooltip(7, { tooltip: tooltipParts({ source: 'classic' }) }))
        expect(classic.wrapper.get('.tooltip__footer').text()).toBe('Data: Classic fallback, numbers may differ')
        const forever = await card(itemTooltip(8, { tooltip: tooltipParts({ source: 'forever' }) }))
        expect(forever.wrapper.find('.tooltip__footer').exists()).toBe(false)
    })

    it('names a variant and lists its random enchantment without amounts', async () => {
        const label = { name: 'of the Whale', stats: ['spirit', 'stamina'], level: 16 }
        const { wrapper } = await card(
            itemTooltip(9776, { name: 'Bandit Boots', tooltip: tooltipParts({ slot: 'Feet' }) }),
            label,
        )
        expect(wrapper.get('.tooltip__name').text()).toBe('Bandit Boots of the Whale')
        expect(wrapper.get('.tooltip__enchant').text()).toBe('Random enchantment: Spirit, Stamina')
        expect(wrapper.get('.tooltip__scaling').text()).toBe('Scales as level 16')
        expect(wrapper.get('.tooltip__enchant-note').text()).toBe(
            'Amounts of the random enchantment are not available.',
        )
    })

    it('leaves out what a variant label does not know and shows nothing for the plain item', async () => {
        const levelOnly = await card(itemTooltip(10, { tooltip: tooltipParts() }), { name: null, stats: [], level: 20 })
        expect(levelOnly.wrapper.get('.tooltip__name').text()).toBe('Item 10')
        expect(levelOnly.wrapper.find('.tooltip__enchant').exists()).toBe(false)
        expect(levelOnly.wrapper.get('.tooltip__scaling').text()).toBe('Scales as level 20')
        expect(levelOnly.wrapper.find('.tooltip__enchant-note').exists()).toBe(false)
        const plain = await card(itemTooltip(11, { tooltip: tooltipParts() }), undefined)
        expect(plain.wrapper.find('.tooltip__enchant-note').exists()).toBe(false)
        expect(plain.wrapper.find('.tooltip__scaling').exists()).toBe(false)
    })

    it('shows the variant name on an item without details too', async () => {
        const { wrapper } = await card(itemTooltip(13, { name: 'Boots', tooltip: null }), {
            name: 'of the Owl',
            stats: [],
            level: null,
        })
        expect(wrapper.get('.tooltip__name').text()).toBe('Boots of the Owl')
    })

    it('takes every colour from the theme', () => {
        expect(source).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(\s*\d/)
        expect(source).toContain('--v-theme-tooltip-bonus')
        expect(source).toContain('--v-theme-tooltip-gold')
    })
})
