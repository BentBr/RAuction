import { useI18n } from 'vue-i18n'

import { type MaybeVariantLabel, variantText } from '@/utils/variants'

/** `variantText` bound to the active language: what a variant reads as, from its key and label. */
export function useVariantText(): (key: string, label: MaybeVariantLabel) => string {
    const i18n = useI18n()
    const translator = {
        t: (key: string, named?: Record<string, unknown>) => (named ? i18n.t(key, named) : i18n.t(key)),
        has: (key: string) => i18n.te(key),
    }
    return (key, label) => variantText(key, label, translator)
}
