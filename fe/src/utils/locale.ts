/** The locale of every date and time: the browser's, read in this one place. */
export function dateLocale(): string | undefined {
    return typeof navigator === 'undefined' || navigator.language === '' ? undefined : navigator.language
}

const dateFormats = new Map<string, Intl.DateTimeFormat>()
const relativeFormats = new Map<string, Intl.RelativeTimeFormat>()

/**
 * A date and time formatter in the browser's locale (or `locale`, for a caller that must not depend on
 * the browser); the same options give the same instance.
 */
export function dateFormat(
    options: Intl.DateTimeFormatOptions,
    locale: string | undefined = dateLocale(),
): Intl.DateTimeFormat {
    const key = `${locale ?? ''}|${JSON.stringify(options)}`
    const known = dateFormats.get(key)
    if (known !== undefined) return known
    const created = new Intl.DateTimeFormat(locale, options)
    dateFormats.set(key, created)
    return created
}

/** A relative time formatter ("5 minutes ago") in the browser's locale. */
export function relativeFormat(options: Intl.RelativeTimeFormatOptions): Intl.RelativeTimeFormat {
    const key = `${dateLocale() ?? ''}|${JSON.stringify(options)}`
    const known = relativeFormats.get(key)
    if (known !== undefined) return known
    const created = new Intl.RelativeTimeFormat(dateLocale(), options)
    relativeFormats.set(key, created)
    return created
}
