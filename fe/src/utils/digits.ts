/** The digits of a typed text, cut to `maxLength`. */
export function sanitizeDigits(raw: string | null | undefined, maxLength: number): string {
    return (raw ?? '').replace(/\D/g, '').slice(0, maxLength)
}
