const MODIFIER_PART = /^m:/

/**
 * A variant key in the current form. Keys written before variants stopped depending on the scaling
 * id carry modifier parts (`b:12719;m:28=5249`, `m:28=7566`); those parts are dropped, so a key
 * of modifiers only is the plain item (the empty key).
 */
export function normalizeVariantKey(key: string): string {
    return key
        .split(';')
        .filter((part) => !MODIFIER_PART.test(part))
        .join(';')
}
