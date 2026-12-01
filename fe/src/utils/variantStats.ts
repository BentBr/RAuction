/** The stats a variant label can name (the contract types them as free text, so others may arrive). */
export const VARIANT_STATS = [
    'agility',
    'strength',
    'intellect',
    'spirit',
    'stamina',
    'defense_rating',
    'attack_power',
    'spell_healing',
    'spell_damage',
    'mana_regeneration',
    'spell_power',
    'health_regeneration',
    'fire_resistance',
    'frost_resistance',
    'shadow_resistance',
    'nature_resistance',
    'arcane_resistance',
] as const

export type VariantStat = (typeof VARIANT_STATS)[number]
