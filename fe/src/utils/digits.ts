/** The digits of a typed text, cut to `maxLength`; a number above `max` becomes `max`. */
export function sanitizeDigits(raw: string | null | undefined, maxLength: number, max?: number): string {
    const digits = (raw ?? '').replace(/\D/g, '').slice(0, maxLength)
    return max !== undefined && digits !== '' && Number(digits) > max ? String(max) : digits
}
