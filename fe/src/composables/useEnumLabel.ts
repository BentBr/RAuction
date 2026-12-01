import { useI18n } from 'vue-i18n'

/** Translate a value the API sends as free text (`status`, `kind`, ...); an unknown value shows as it is. */
export function useEnumLabel() {
    const i18n = useI18n()
    return (prefix: string, value: string): string => {
        const key = `${prefix}.${value}`
        return i18n.te(key) ? i18n.t(key) : value
    }
}
