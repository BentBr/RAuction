import { useI18n } from 'vue-i18n'

/**
 * The text of an API value under an i18n map (`scans.statuses`, `item.listings.timeLefts`, ...).
 *
 * The values read through it are contract enums: a scan's kind, status, status hint and failure,
 * and a listing's time left. Their maps are typed `satisfies Record<ContractEnum, string>`, so a
 * value without a text fails `typecheck`. The fallback is for the running page only: one loaded
 * before an API upgrade can meet a value added since, and shows it as it is instead of a message key.
 * The two values the contract still sends as free text do not come through here: an item quality is
 * only coloured (`qualityVar` reads an unknown one as common) and `HealthView` maps the health
 * status itself, with a neutral text for one it does not know.
 */
export function useEnumLabel() {
    const i18n = useI18n()
    return (prefix: string, value: string): string => {
        const key = `${prefix}.${value}`
        return i18n.te(key) ? i18n.t(key) : value
    }
}
