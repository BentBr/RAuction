import type { VariantStat } from '@/utils/variantStats'

export default {
    variant: {
        standard: 'Standard',
        level: 'level {level}',
        levelOnly: 'Level {level}',
        named: '{name} ({stats})',
        listSeparator: ', ',
        partSeparator: ' · ',
        stats: {
            agility: 'Agility',
            strength: 'Strength',
            intellect: 'Intellect',
            spirit: 'Spirit',
            stamina: 'Stamina',
            defense_rating: 'Defense rating',
            attack_power: 'Attack power',
            spell_healing: 'Healing',
            spell_damage: 'Spell damage',
            mana_regeneration: 'Mana regeneration',
            spell_power: 'Spell power',
            health_regeneration: 'Health regeneration',
            fire_resistance: 'Fire resistance',
            frost_resistance: 'Frost resistance',
            shadow_resistance: 'Shadow resistance',
            nature_resistance: 'Nature resistance',
            arcane_resistance: 'Arcane resistance',
        } satisfies Record<VariantStat, string>,
    },
}
