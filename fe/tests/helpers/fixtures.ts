import type { Faction, FactionFigures, Health, Ruleset, RulesetItem, RulesetMarket, Scan } from '@/api/types'

const HOUSE_IDS: Record<Faction, number> = { alliance: 110, horde: 113, neutral: 116 }

/** One house of a ruleset; `empty` zeroes the listing counts. */
export function rulesetMarket(
    faction: Faction,
    options: { houseId?: number; empty?: boolean; items?: number; commodities?: number } = {},
): RulesetMarket {
    const empty = options.empty ?? false
    const kind = (count: number) => ({
        listing_count: empty ? 0 : count,
        last_checked_at: null,
        last_modified_at: null,
    })
    return {
        house_id: options.houseId ?? HOUSE_IDS[faction],
        faction,
        name: faction === 'neutral' ? 'Blackwater' : faction === 'horde' ? 'Horde' : 'Alliance',
        empty,
        items: kind(options.items ?? 1000),
        commodities: kind(options.commodities ?? 500),
    }
}

/** A ruleset with its three houses unless `markets` says otherwise. */
export function ruleset(key: string, options: { name?: string; markets?: RulesetMarket[] } = {}): Ruleset {
    return {
        key,
        name: options.name ?? key.toUpperCase(),
        markets: options.markets ?? [rulesetMarket('alliance'), rulesetMarket('horde'), rulesetMarket('neutral')],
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

/** A healthy service; override fields per test. */
export function health(overrides: Partial<Health> = {}): Health {
    return {
        status: 'ok',
        version: '0.1.0',
        db_ok: true,
        db_latency_us: 1234,
        server_duration_us: 2500,
        scanner_ok: true,
        last_check_age_seconds: 42,
        last_scan_age_seconds: 300,
        request_id: '123e4567-e89b-12d3-a456-426614174000',
        ...overrides,
    }
}

/** The figures of one faction; listed at `price` copper, or not listed when it is `null`. */
export function figures(price: number | null, overrides: Partial<FactionFigures> = {}): FactionFigures {
    return {
        house_id: 110,
        min_price: price,
        quantity: price === null ? 0 : 12,
        estimated_sold_per_day: price === null ? 0 : 3,
        ...overrides,
    }
}

/** An item list row with the lowest price and spread derived from the three faction prices. */
export function rulesetItem(
    id: number,
    prices: { alliance?: number | null; horde?: number | null; neutral?: number | null } = {},
    overrides: Partial<RulesetItem> = {},
): RulesetItem {
    const { alliance = null, horde = null, neutral = null } = prices
    const listed = [alliance, horde, neutral].filter((price): price is number => price !== null)
    return {
        item_id: id,
        name: `Item ${String(id)}`,
        quality: 'EPIC',
        class_id: 2,
        subclass_id: 1,
        icon_url: null,
        lowest_price: listed.length === 0 ? null : Math.min(...listed),
        spread: listed.length < 2 ? null : Math.max(...listed) - Math.min(...listed),
        alliance: figures(alliance),
        horde: figures(horde, { house_id: 113 }),
        neutral: figures(neutral, { house_id: 116 }),
        ...overrides,
    }
}
