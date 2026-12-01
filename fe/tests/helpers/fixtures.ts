import type { Market, Scan } from '@/api/types'

/** A market (auction house) with listings, or an empty one. */
export function market(houseId: number, options: { name?: string; empty?: boolean } = {}): Market {
    const count = options.empty === true ? 0 : 1500
    const status = { listing_count: count, last_checked_at: null, last_modified_at: null }
    return {
        house_id: houseId,
        name: options.name ?? `House ${String(houseId)}`,
        empty: options.empty ?? false,
        items: { ...status },
        commodities: { ...status },
    }
}

/** A stored scan that went fine; override fields per test. */
export function scan(id: number, overrides: Partial<Scan> = {}): Scan {
    return {
        id,
        kind: 'items',
        started_at: '2026-12-01T01:00:00Z',
        source_modified_at: '2026-12-01T00:55:00Z',
        listing_count: 1234,
        skipped_count: 2,
        status: 'ok',
        error: null,
        ...overrides,
    }
}
