import type { MaybeVariantLabel } from './variants'

/** An item's name as its tooltip heads it: the variant's suffix ("of the Whale") follows the name. */
export function tooltipTitle(name: string, label: MaybeVariantLabel | undefined): string {
    const suffix = label?.name ?? null
    return suffix === null ? name : `${name} ${suffix}`
}
