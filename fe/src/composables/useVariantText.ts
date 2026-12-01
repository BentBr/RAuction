import { useI18n } from 'vue-i18n'

import { type MaybeVariantLabel, statsText, type VariantTranslator, variantText } from '@/utils/variants'

/** `variantText` bound to the active language: what a variant reads as, from its key and label. */
export function useVariantText(): (key: string, label: MaybeVariantLabel) => string {
    const translator = useVariantTranslator()
    return (key, label) => variantText(key, label, translator)
}

/** The stat kinds of a variant label as one text ("Agility, Stamina") in the active language. */
export function useVariantStatsText(): (stats: readonly string[]) => string {
    const translator = useVariantTranslator()
    return (stats) => statsText(stats, translator)
}

function useVariantTranslator(): VariantTranslator {
    const i18n = useI18n()
    return {
        t: (key: string, named?: Record<string, unknown>) => (named ? i18n.t(key, named) : i18n.t(key)),
        has: (key: string) => i18n.te(key),
    }
}
